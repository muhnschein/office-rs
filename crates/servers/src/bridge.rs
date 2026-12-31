// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::place::{Item, Place, Server, WaysToSave};
use crate::saving::{print_of, whole, Known, NotSaved, Print, Version};
use crate::trouble::Trouble;
use futures_lite::{future, StreamExt};
use netvfs_bridge_proto::{
    entry_kind, value_bytes, value_i64, Bridge1Proxy, BridgeError, Connection, ErrorName, Fd, Opts,
    OptsBuilder, OwnedVariant, ProxyResult, Signal, SignalStream, WireEntry,
};
use std::collections::{HashMap, VecDeque};
use std::fs::{self, File, OpenOptions};
use std::future::Future;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::io::{self, ErrorKind};
use std::os::fd::AsFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::UnixStream;
use tokio::runtime::{Builder, Runtime};
use tokio::sync::watch;
use tokio::time::{sleep, timeout, timeout_at, Instant};

#[cfg(test)]
mod tests;

const REPLACES_ONLY_UNCHANGED: &str = "replace-if-unchanged";
const IN_ONE_STEP: [&str; 2] = ["ConditionalReplace", "AtomicReplace"];
const DECIDED: &str = "decided";
const GREETING_TAKES_AT_MOST: Duration = Duration::from_secs(10);
const ANSWER_TAKES_AT_MOST: Duration = Duration::from_mins(2);
const STOPPING_TAKES_AT_MOST: Duration = Duration::from_secs(10);
const LOOKS_AT_A_CHANGING_FILE: usize = 3;
const OWNER_ONLY: u32 = 0o600;

type Extra = HashMap<String, OwnedVariant>;
type Progress<'a> = &'a mut dyn FnMut(u64, Option<u64>);

#[derive(Clone, Debug, Default)]
pub struct Stop(Arc<watch::Sender<bool>>);

impl Stop {
    pub fn now(&self) {
        self.0.send_replace(true);
    }

    pub(crate) fn is_wanted(&self) -> bool {
        *self.0.borrow()
    }

    async fn wanted(&self) {
        let mut hears = self.0.subscribe();
        if hears.wait_for(|stop| *stop).await.is_err() {
            future::pending::<()>().await;
        }
    }

    pub(crate) async fn lets_finish<T>(&self, work: impl Future<Output = T>) -> Option<T> {
        let given_up = async {
            self.wanted().await;
            sleep(STOPPING_TAKES_AT_MOST).await;
            None
        };
        future::or(async { Some(work.await) }, given_up).await
    }
}

#[derive(Debug)]
pub struct Bridge {
    talk: Talk,
    is_decided: bool,
    runtime: Runtime,
}

impl Bridge {
    pub fn connect(socket: &Path, app: &str, scratch: &Path) -> Result<Self, Trouble> {
        let runtime = Builder::new_current_thread()
            .enable_all()
            .build()
            .ok()
            .ok_or(Trouble::Failed)?;
        let greeted = runtime
            .block_on(async { timeout(GREETING_TAKES_AT_MOST, Talk::start(socket, app, scratch)).await });
        let (talk, is_decided) = greeted.ok().ok_or(Trouble::Failed)??;
        Ok(Self {
            talk,
            is_decided,
            runtime,
        })
    }

    pub fn is_decided(&self) -> bool {
        self.is_decided
    }

    pub fn ask_again(&mut self) -> Result<(), Trouble> {
        let proxy = self.talk.proxy();
        let asked = self.talk.call(proxy.request_consent());
        Ok(self.runtime.block_on(asked)?)
    }

    pub fn servers(&mut self) -> Result<Vec<Server>, Trouble> {
        let proxy = self.talk.proxy();
        let locations = self.runtime.block_on(self.talk.call(proxy.list_locations()))?;
        Ok(locations.iter().map(Server::of).collect())
    }

    pub fn ways_to_save(&mut self, server: &Server, stop: &Stop) -> Result<WaysToSave, Trouble> {
        let proxy = self.talk.proxy();
        let asked = self.talk.ask(proxy.capabilities(&server.id), stop);
        let offered = self.runtime.block_on(asked)?.flags;
        let in_one_step = offered.iter().any(|flag| IN_ONE_STEP.contains(&flag.as_str()));
        Ok(server.ways_to_save(self.talk.replaces_only_unchanged && in_one_step))
    }

    pub fn folder(&mut self, folder: &Place, stop: &Stop) -> Result<Vec<Item>, Trouble> {
        self.runtime.block_on(self.talk.list(folder, stop))
    }

    pub fn fetch(
        &mut self,
        place: &Place,
        into: &File,
        most: u64,
        stop: &Stop,
        progress: Progress,
    ) -> Result<Known, Trouble> {
        let fetched = self.talk.fetch(place, into, most, stop, progress);
        self.runtime.block_on(fetched).map(Known::from)
    }

    pub fn save(
        &mut self,
        place: &Place,
        from: &File,
        known: &mut Known,
        stop: &Stop,
        progress: Progress,
    ) -> Result<(), NotSaved> {
        let saved = self.talk.save(place, from, known, stop, progress);
        self.runtime.block_on(saved)
    }

    pub fn create(
        &mut self,
        place: &Place,
        from: &File,
        stop: &Stop,
        progress: Progress,
    ) -> Result<Known, NotSaved> {
        self.runtime
            .block_on(self.talk.create(place, from, stop, progress))
    }
}

pub(crate) struct Unfinished {
    pub error: BridgeError,
    pub may_have_landed: bool,
}

impl Unfinished {
    fn stopped(may_have_landed: bool) -> Self {
        Self {
            error: BridgeError::remote(ErrorName::Canceled, ""),
            may_have_landed,
        }
    }

    pub fn detail(&self) -> Option<&str> {
        match &self.error {
            BridgeError::Remote { detail, .. } => detail.as_deref(),
            _ => None,
        }
    }
}

impl From<Unfinished> for Trouble {
    fn from(unfinished: Unfinished) -> Self {
        unfinished.error.into()
    }
}

#[derive(Debug)]
pub(crate) struct Talk {
    connection: Connection,
    signals: SignalStream,
    early: VecDeque<Signal>,
    scratch: PathBuf,
    pub is_over: bool,
    pub replaces_only_unchanged: bool,
}

enum Heard<T> {
    Answer(T),
    Signal(Option<Result<Signal, BridgeError>>),
}

impl Talk {
    async fn start(socket: &Path, app: &str, scratch: &Path) -> Result<(Self, bool), Trouble> {
        let stream = UnixStream::connect(socket)
            .await
            .map_err(|error| match error.kind() {
                ErrorKind::NotFound | ErrorKind::ConnectionRefused => Trouble::NoNetvfs,
                _ => Trouble::Failed,
            })?;
        let connection = Connection::from_stream(stream)
            .await
            .ok()
            .ok_or(Trouble::Failed)?;
        let signals = connection.signals();
        let mut talk = Self {
            connection,
            signals,
            early: VecDeque::new(),
            scratch: scratch.to_owned(),
            is_over: false,
            replaces_only_unchanged: false,
        };
        let proxy = talk.proxy();
        talk.call(proxy.hello(app)).await.ok().ok_or(Trouble::Failed)?;
        let features = match talk.call(proxy.get_features()).await {
            Err(BridgeError::UnknownMethod(_)) => Vec::new(),
            features => features?,
        };
        talk.replaces_only_unchanged = features.iter().any(|name| name == REPLACES_ONLY_UNCHANGED);
        let consent = talk.call(proxy.get_consent()).await?;
        Ok((talk, consent == DECIDED))
    }

    pub fn proxy(&self) -> Bridge1Proxy<'static> {
        self.connection.proxy().clone()
    }

    pub async fn call<T>(&mut self, call: impl Future<Output = ProxyResult<T>>) -> Result<T, BridgeError> {
        let answer = timeout(ANSWER_TAKES_AT_MOST, self.answer(Box::pin(call))).await;
        answer.unwrap_or_else(|_| Err(BridgeError::Disconnected(String::new())))
    }

    async fn answer<T>(&mut self, call: impl Future<Output = ProxyResult<T>>) -> Result<T, BridgeError> {
        let mut call = pin!(call);
        loop {
            let signals = &mut self.signals;
            let answer = async { Heard::Answer(call.as_mut().await) };
            match future::or(answer, async { Heard::Signal(signals.next().await) }).await {
                Heard::Answer(answer) => return answer.map_err(BridgeError::from),
                Heard::Signal(Some(Ok(signal))) => self.early.push_back(signal),
                Heard::Signal(Some(Err(BridgeError::Protocol(_)))) => {}
                Heard::Signal(_) => return call.await.map_err(BridgeError::from),
            }
        }
    }

    async fn briefly(&mut self, call: impl Future<Output = ProxyResult<()>>) {
        let answer = timeout(STOPPING_TAKES_AT_MOST, self.call(call)).await;
        drop(answer);
    }

    async fn ask<T>(
        &mut self,
        call: impl Future<Output = ProxyResult<T>>,
        stop: &Stop,
    ) -> Result<T, Trouble> {
        let answer = async { self.call(call).await.map_err(Trouble::from) };
        let stopped = async {
            stop.wanted().await;
            Err(Trouble::Stopped)
        };
        future::or(stopped, answer).await
    }

    async fn signal(&mut self) -> Result<Signal, BridgeError> {
        if let Some(signal) = self.early.pop_front() {
            return Ok(signal);
        }
        self.signals
            .next()
            .await
            .unwrap_or_else(|| Err(BridgeError::Disconnected(String::new())))
    }

    async fn signal_or_stop(&mut self, stop: &Stop) -> Option<Result<Signal, BridgeError>> {
        let signal = async { Some(self.signal().await) };
        let stopped = async {
            stop.wanted().await;
            None
        };
        future::or(stopped, signal).await
    }

    async fn list(&mut self, folder: &Place, stop: &Stop) -> Result<Vec<Item>, Trouble> {
        self.early.clear();
        let proxy = self.proxy();
        let call = proxy.list(&folder.server, &folder.path, "", 0);
        let request = self.ask(call, stop).await?;
        let mut items = Vec::new();
        loop {
            let Some(signal) = self.signal_or_stop(stop).await else {
                self.briefly(proxy.cancel(request)).await;
                return Err(Trouble::Stopped);
            };
            match signal? {
                Signal::ListBatch { req, entries } if req == request => {
                    items.extend(entries.into_iter().filter_map(Item::of));
                }
                Signal::ListDone { req, error, message } if req == request => {
                    let error = BridgeError::from_bare(&error, &message, &Extra::new());
                    return error.map_or(Ok(items), |error| Err(error.into()));
                }
                _ => {}
            }
        }
    }

    async fn finish(&mut self, job: u32, stop: &Stop, progress: Progress<'_>) -> Result<Extra, Unfinished> {
        let mut stopped_by = None;
        loop {
            let heard = if let Some(latest) = stopped_by {
                let heard = timeout_at(latest, self.signal()).await;
                heard.unwrap_or_else(|_| Err(BridgeError::remote(ErrorName::Canceled, "")))
            } else if let Some(heard) = self.signal_or_stop(stop).await {
                heard
            } else {
                stopped_by = Instant::now().checked_add(STOPPING_TAKES_AT_MOST);
                let proxy = self.proxy();
                self.briefly(proxy.cancel(job)).await;
                continue;
            };
            match heard {
                Ok(Signal::JobProgress { job: of, done, total }) if of == job => {
                    progress(u64::try_from(done).unwrap_or(0), u64::try_from(total).ok());
                }
                Ok(Signal::JobFinished {
                    job: of,
                    error,
                    message,
                    extra,
                }) if of == job => {
                    let may_have_landed = extra.contains_key("size");
                    let failed = BridgeError::from_bare(&error, &message, &extra);
                    return failed.map_or(Ok(extra), |error| {
                        Err(Unfinished {
                            error,
                            may_have_landed,
                        })
                    });
                }
                Ok(_) | Err(BridgeError::Protocol(_)) => {}
                Err(error) => {
                    self.is_over = true;
                    return Err(Unfinished {
                        error,
                        may_have_landed: true,
                    });
                }
            }
        }
    }

    pub async fn upload(
        &mut self,
        place: &Place,
        from: &File,
        options: &Opts,
        stop: &Stop,
        progress: Progress<'_>,
    ) -> Result<Extra, Unfinished> {
        if stop.is_wanted() {
            return Err(Unfinished::stopped(false));
        }
        self.early.clear();
        let proxy = self.proxy();
        let call = proxy.upload(&place.server, &place.path, Fd::from(from.as_fd()), options);
        let called = stop.lets_finish(self.call(call)).await;
        let called = called.ok_or_else(|| Unfinished::stopped(true))?;
        let job = called.map_err(|error| Unfinished {
            may_have_landed: matches!(error, BridgeError::Disconnected(_)),
            error,
        })?;
        self.finish(job, stop, progress).await
    }

    async fn stat(&mut self, place: &Place, through_link: bool, stop: &Stop) -> Result<WireEntry, Trouble> {
        let proxy = self.proxy();
        let call = proxy.stat(&place.server, &place.path, through_link, "");
        self.ask(call, stop).await
    }

    async fn look(&mut self, place: &Place, stop: &Stop) -> Result<(WireEntry, Version), Trouble> {
        let entry = self.stat(place, false, stop).await?;
        if entry.kind == entry_kind::SYMLINK {
            let target = self.stat(place, true, stop).await?;
            return Ok((target, Version::default()));
        }
        let version = Version::of(&entry);
        Ok((entry, version))
    }

    pub async fn version(&mut self, place: &Place, stop: &Stop) -> Result<Version, Trouble> {
        Ok(self.look(place, stop).await?.1)
    }

    pub async fn fetch(
        &mut self,
        place: &Place,
        into: &File,
        most: u64,
        stop: &Stop,
        progress: Progress<'_>,
    ) -> Result<Version, Trouble> {
        for _ in 0..LOOKS_AT_A_CHANGING_FILE {
            let (before, version) = self.look(place, stop).await?;
            if before.kind != entry_kind::FILE {
                return Err(Trouble::Unsupported);
            }
            if u64::try_from(before.size).is_ok_and(|size| size > most) {
                return Err(Trouble::TooLarge);
            }
            let length = self
                .download(place, into, before.size, most, stop, progress)
                .await?;
            if length > most {
                return Err(Trouble::TooLarge);
            }
            let (after, _) = self.look(place, stop).await?;
            if is_whole(before.size, length) && Version::of(&before) == Version::of(&after) {
                return Ok(version);
            }
        }
        Err(Trouble::KeepsChanging)
    }

    async fn download(
        &mut self,
        place: &Place,
        into: &File,
        size: i64,
        most: u64,
        stop: &Stop,
        progress: Progress<'_>,
    ) -> Result<u64, Trouble> {
        into.set_len(0).ok().ok_or(Trouble::PhoneDisk)?;
        self.early.clear();
        let options = OptsBuilder::new().int("size", size_to_ask(size, most)).build();
        let proxy = self.proxy();
        let call = proxy.download(&place.server, &place.path, Fd::from(into.as_fd()), &options);
        let called = stop.lets_finish(self.call(call)).await;
        let job = called.ok_or(Trouble::Stopped)??;
        let finished = self.finish(job, stop, progress).await;
        finished.map_err(|unfinished| match unfinished.into() {
            Trouble::Full => Trouble::PhoneDisk,
            trouble => trouble,
        })?;
        let about = into.metadata().ok().ok_or(Trouble::PhoneDisk)?;
        Ok(about.len())
    }

    pub async fn print_there(
        &mut self,
        place: &Place,
        most: u64,
        stop: &Stop,
    ) -> Result<(Version, Print), Trouble> {
        let file = scratch_file(&self.scratch).ok().ok_or(Trouble::PhoneDisk)?;
        let version = self.fetch(place, &file, most, stop, &mut |_, _| ()).await?;
        let print = print_of(&file).ok().ok_or(Trouble::PhoneDisk)?;
        Ok((version, print))
    }

    pub async fn clear_away(&mut self, place: &Place) {
        let proxy = self.proxy();
        self.briefly(proxy.remove_file(&place.server, &place.path)).await;
    }

    pub async fn rename(&mut self, from: &Place, to: &Place) -> Result<(), Trouble> {
        let proxy = self.proxy();
        let call = proxy.rename(&from.server, &from.path, &to.path, false);
        Ok(self.call(call).await?)
    }
}

fn size_to_ask(told: i64, most: u64) -> i64 {
    if told < 0 {
        whole(most.saturating_add(1))
    } else {
        told
    }
}

pub(crate) fn is_whole(told: i64, length: u64) -> bool {
    told < 0 || u64::try_from(told) == Ok(length)
}

fn scratch_file(folder: &Path) -> io::Result<File> {
    let path = folder.join(format!(".from-server-{}", chance()));
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(OWNER_ONLY)
        .open(&path)?;
    fs::remove_file(&path)?;
    Ok(file)
}

pub(crate) fn chance() -> String {
    format!("{:016x}", RandomState::new().build_hasher().finish())
}

impl Version {
    fn of(entry: &WireEntry) -> Self {
        Self {
            etag: entry.etag.clone(),
            modified_ms: entry.mtime_ms,
            size: entry.size,
        }
    }

    pub(crate) fn told(extra: &Extra) -> Self {
        let number = |key: &str| extra.get(key).and_then(|value| value_i64(value)).unwrap_or(-1);
        Self {
            etag: extra
                .get("etag")
                .and_then(|value| value_bytes(value))
                .unwrap_or_default(),
            modified_ms: number("mtimeMs"),
            size: number("size"),
        }
    }
}
