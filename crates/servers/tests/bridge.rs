// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used)]
use netvfs_bridge_proto::access::Level;
use netvfs_bridge_proto::fake::{Consent, FakeBridge, JobFailure, Listener};
use servers::{Bridge, Known, NotSaved, Place, Stop, Trouble, WaysToSave};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use tempfile::TempDir;
use tokio::runtime::{Builder, Runtime};

const HOME: &str = "account:1";
const PLENTY: u64 = 1 << 20;
const MANY_STEPS: usize = 100_000;

struct World {
    fake: FakeBridge,
    dir: TempDir,
    _listener: Listener,
    runtime: Runtime,
}

impl World {
    fn new() -> World {
        let runtime = Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let dir = TempDir::new().unwrap();
        let fake = FakeBridge::new();
        let listener = runtime.block_on(async {
            fake.add_account(1, "nextcloud", "Home", "cloud.example").await;
            fake.listen(&dir.path().join("bridge.sock")).unwrap()
        });
        World {
            fake,
            dir,
            _listener: listener,
            runtime,
        }
    }

    fn socket(&self) -> PathBuf {
        self.dir.path().join("bridge.sock")
    }

    fn try_bridge(&self) -> Result<Bridge, Trouble> {
        Bridge::connect(&self.socket(), "test", self.dir.path())
    }

    fn bridge(&self) -> Bridge {
        self.try_bridge().unwrap()
    }

    fn put(&self, name: &str, data: &[u8]) {
        self.fake.put_file(HOME, name.as_bytes(), data);
    }

    fn there(&self, name: &str) -> Option<Vec<u8>> {
        self.fake.file(HOME, name.as_bytes())
    }

    fn link(&self, target: &str, name: &str) {
        self.fake.put_symlink(HOME, name.as_bytes(), target.as_bytes());
    }

    fn times(&self, method: &str) -> usize {
        self.fake.calls_of(method).len()
    }

    fn opened(&self, bridge: &mut Bridge, name: &str) -> Known {
        fetch(bridge, name).unwrap().1
    }

    fn names(&self, bridge: &mut Bridge) -> Vec<String> {
        let items = bridge.folder(&at(""), &Stop::default()).unwrap();
        items
            .into_iter()
            .map(|item| String::from_utf8(item.name).unwrap())
            .collect()
    }
}

fn at(name: &str) -> Place {
    Place::new(HOME, name.as_bytes())
}

fn content(mut file: &File) -> Vec<u8> {
    let mut data = Vec::new();
    file.seek(SeekFrom::Start(0)).unwrap();
    file.read_to_end(&mut data).unwrap();
    data
}

fn holding(data: &[u8]) -> File {
    let mut file = tempfile::tempfile().unwrap();
    file.write_all(data).unwrap();
    file
}

fn fetch(bridge: &mut Bridge, name: &str) -> Result<(Vec<u8>, Known), Trouble> {
    let file = holding(b"left over from an earlier, longer document");
    let known = bridge.fetch(&at(name), &file, PLENTY, &Stop::default(), &mut |_, _| ())?;
    Ok((content(&file), known))
}

fn save(bridge: &mut Bridge, name: &str, data: &[u8], known: &mut Known) -> Result<(), NotSaved> {
    bridge.save(&at(name), &holding(data), known, &Stop::default(), &mut |_, _| ())
}

fn create(bridge: &mut Bridge, name: &str, data: &[u8]) -> Result<Known, NotSaved> {
    bridge.create(&at(name), &holding(data), &Stop::default(), &mut |_, _| ())
}

fn cut(method: &str, after: u64) -> JobFailure {
    JobFailure::new(method, after, "ConnectionLost", "cut")
}

#[test]
fn without_netvfs_there_is_no_bridge() {
    let dir = TempDir::new().unwrap();
    let connect = |name: &str| Bridge::connect(&dir.path().join(name), "test", dir.path()).err();
    assert_eq!(connect("bridge.sock"), Some(Trouble::NoNetvfs));
    drop(UnixListener::bind(dir.path().join("removed.sock")).unwrap());
    assert!(dir.path().join("removed.sock").exists());
    assert_eq!(connect("removed.sock"), Some(Trouble::NoNetvfs));
}

#[test]
fn a_bridge_that_turns_the_app_away_is_a_failure_and_not_a_missing_netvfs() {
    let world = World::new();
    world.fake.fail_next("Hello", "PermissionDenied", "who are you");
    assert_eq!(world.try_bridge().err(), Some(Trouble::Failed));
    world.fake.set_accepting(false);
    assert_eq!(world.try_bridge().err(), Some(Trouble::Failed));
}

#[test]
fn an_open_question_about_the_permission_can_be_asked_again() {
    let world = World::new();
    assert!(world.bridge().is_decided());
    world.runtime.block_on(world.fake.set_consent(Consent::Unknown));
    let mut bridge = world.bridge();
    assert!(!bridge.is_decided());
    let asked = world.fake.consent_requests();
    bridge.ask_again().unwrap();
    assert_eq!(world.fake.consent_requests(), asked + 1);
}

#[test]
fn servers_tell_what_may_be_done_there_and_what_they_wait_for() {
    let world = World::new();
    let rights = [
        (Level::Read, true, WaysToSave::NotThere),
        (Level::Add, false, WaysToSave::OnlyAsCopy),
        (Level::ReadAdd, true, WaysToSave::OnlyAsCopy),
        (Level::Full, true, WaysToSave::InPlace),
    ];
    for (level, shows_files, ways) in rights {
        world.runtime.block_on(world.fake.set_access(HOME, Some(level)));
        let mut bridge = world.bridge();
        let server = bridge.servers().unwrap().remove(0);
        assert_eq!((server.id.as_str(), server.name.as_str()), (HOME, "Home"));
        assert_eq!(server.shows_files(), shows_files, "{level:?}");
        assert_eq!(
            bridge.ways_to_save(&server, &Stop::default()),
            Ok(ways),
            "{level:?}"
        );
        assert_eq!(server.trouble, None);
    }
    for (attention, trouble) in [
        ("auth-failed", Trouble::SignIn),
        ("server-identity-changed", Trouble::Identity),
    ] {
        world
            .runtime
            .block_on(world.fake.set_attention(HOME, Some(attention)));
        let server = world.bridge().servers().unwrap().remove(0);
        assert_eq!(server.trouble, Some(trouble));
    }
}

#[test]
fn a_file_is_replaced_only_where_that_takes_one_step() {
    let world = World::new();
    world.put("doc", b"old");
    for (flag, replaces) in [
        ("Symlinks", false),
        ("AtomicReplace", true),
        ("ConditionalReplace", true),
    ] {
        world.fake.set_capabilities(HOME, &[flag], &[], 255);
        let mut bridge = world.bridge();
        let server = bridge.servers().unwrap().remove(0);
        let mut known = world.opened(&mut bridge, "doc");
        let before = world.there("doc").unwrap();
        let saved = save(&mut bridge, "doc", flag.as_bytes(), &mut known);
        let (ways, outcome, left) = if replaces {
            (WaysToSave::InPlace, Ok(()), flag.as_bytes().to_vec())
        } else {
            (WaysToSave::OnlyAsCopy, Err(NotSaved::OnlyAsCopy), before)
        };
        assert_eq!(bridge.ways_to_save(&server, &Stop::default()), Ok(ways), "{flag}");
        assert_eq!(saved, outcome, "{flag}");
        assert_eq!(world.there("doc"), Some(left), "{flag}");
    }
}

#[test]
fn a_bridge_that_cannot_watch_the_version_is_never_sent_the_file() {
    let world = World::new();
    world.put("doc", b"old");
    for features in [None, Some(&["drives"][..])] {
        world.fake.set_features(features);
        let mut bridge = world.bridge();
        let server = bridge.servers().unwrap().remove(0);
        assert_eq!(
            bridge.ways_to_save(&server, &Stop::default()),
            Ok(WaysToSave::OnlyAsCopy)
        );
        let mut known = world.opened(&mut bridge, "doc");
        assert_eq!(
            save(&mut bridge, "doc", b"new", &mut known),
            Err(NotSaved::OnlyAsCopy)
        );
    }
    assert_eq!(world.times("Upload"), 0);
    assert_eq!(world.there("doc"), Some(b"old".to_vec()));
}

#[test]
fn a_folder_lists_all_it_holds() {
    let world = World::new();
    let mut expected: Vec<String> = (0..1500).map(|n| format!("Report {n:04}.docx")).collect();
    for name in &expected {
        world.put(name, b"1234");
    }
    world.fake.put_dir(HOME, b"Work");
    world.fake.put_special(HOME, b"socket");
    expected.push("Work".to_owned());
    let mut bridge = world.bridge();
    let mut names = world.names(&mut bridge);
    names.sort();
    assert_eq!(names, expected);
    let items = bridge.folder(&at(""), &Stop::default()).unwrap();
    for item in items {
        let size = (!item.is_folder).then_some(4);
        assert_eq!(item.is_folder, item.name == b"Work");
        assert!(item.is_folder || item.size == size);
    }
    assert_eq!(
        bridge.folder(&at("Gone"), &Stop::default()),
        Err(Trouble::Missing)
    );
}

#[test]
fn a_file_arrives_whole_with_its_progress() {
    let world = World::new();
    world.put("doc", b"0123456789");
    world.fake.set_chunk_size(4);
    let mut bridge = world.bridge();
    let file = holding(b"left over from an earlier, longer document");
    let mut seen = Vec::new();
    let mut progress = |done, total| seen.push((done, total));
    let place = at("doc");
    bridge
        .fetch(&place, &file, 10, &Stop::default(), &mut progress)
        .unwrap();
    assert_eq!(content(&file), b"0123456789");
    assert_eq!(seen, [(4, Some(10)), (8, Some(10)), (10, Some(10))]);
    world.put("empty", b"");
    assert_eq!(fetch(&mut bridge, "empty").unwrap().0, b"");
}

#[test]
fn what_is_too_large_or_no_file_is_not_fetched() {
    let world = World::new();
    world.put("doc", b"0123456789");
    world.fake.put_dir(HOME, b"Work");
    let mut bridge = world.bridge();
    let mut fetch = |name: &str, most| {
        let file = holding(b"");
        let fetched = bridge.fetch(&at(name), &file, most, &Stop::default(), &mut |_, _| ());
        fetched.map(|_| ())
    };
    assert_eq!(fetch("doc", 9), Err(Trouble::TooLarge));
    assert_eq!(fetch("Work", PLENTY), Err(Trouble::Unsupported));
    assert_eq!(fetch("Gone", PLENTY), Err(Trouble::Missing));
    assert_eq!(world.times("Download"), 0);
    assert_eq!(fetch("doc", 10), Ok(()));
}

#[test]
fn a_full_phone_is_not_a_full_server() {
    let world = World::new();
    world.put("doc", b"old");
    let mut bridge = world.bridge();
    let full = |method| JobFailure::new(method, 0, "NoSpace", "full");
    world.fake.fail_job(full("Download"));
    assert_eq!(fetch(&mut bridge, "doc").err(), Some(Trouble::PhoneDisk));
    let mut known = world.opened(&mut bridge, "doc");
    world.fake.fail_job(full("Upload"));
    assert_eq!(
        save(&mut bridge, "doc", b"new", &mut known),
        Err(NotSaved::Trouble(Trouble::Full))
    );
}

#[test]
fn a_file_that_changes_while_it_is_fetched_is_fetched_anew() {
    let world = World::new();
    world.put("doc", b"the first text");
    let mut bridge = world.bridge();
    let (file, stop) = (holding(b""), Stop::default());
    let mut changes = 1;
    let mut progress = |_, _| {
        if changes > 0 {
            changes -= 1;
            world.put("doc", b"second");
        }
    };
    let mut known = bridge
        .fetch(&at("doc"), &file, PLENTY, &stop, &mut progress)
        .unwrap();
    assert_eq!(content(&file), b"second");
    assert_eq!(world.times("Download"), 2);
    assert_eq!(save(&mut bridge, "doc", b"mine", &mut known), Ok(()));

    let mut longer = b"x".to_vec();
    let mut progress = |_, _| {
        longer.push(b'x');
        world.put("doc", &longer);
    };
    let fetched = bridge.fetch(&at("doc"), &file, PLENTY, &stop, &mut progress);
    assert_eq!(fetched, Err(Trouble::KeepsChanging));
}

#[test]
fn a_link_opens_and_is_saved_only_as_a_copy() {
    let world = World::new();
    world.put("doc", b"old");
    world.link("doc", "link");
    let mut bridge = world.bridge();
    let (data, mut known) = fetch(&mut bridge, "link").unwrap();
    assert_eq!(data, b"old");
    assert_eq!(
        save(&mut bridge, "link", b"new", &mut known),
        Err(NotSaved::OnlyAsCopy)
    );
    assert_eq!(world.there("doc"), Some(b"old".to_vec()));
}

#[test]
fn one_save_follows_another() {
    let world = World::new();
    for etags in [false, true] {
        world.fake.set_deep_etags(HOME, etags);
        world.put("doc", b"old");
        let mut bridge = world.bridge();
        let mut known = world.opened(&mut bridge, "doc");
        for text in ["a first change", "a second", ""] {
            assert_eq!(save(&mut bridge, "doc", text.as_bytes(), &mut known), Ok(()));
            assert_eq!(world.there("doc"), Some(text.as_bytes().to_vec()));
        }
        assert_eq!(world.names(&mut bridge), ["doc"]);
    }
}

#[test]
fn what_someone_else_saved_or_deleted_is_left_alone() {
    let world = World::new();
    world.put("doc", b"old");
    let mut bridge = world.bridge();
    let mut known = world.opened(&mut bridge, "doc");
    world.put("doc", b"theirs");
    for _ in 0..2 {
        let saved = save(&mut bridge, "doc", b"mine", &mut known);
        assert_eq!(saved, Err(NotSaved::Changed));
        assert_eq!(world.there("doc"), Some(b"theirs".to_vec()));
    }
    let mut known = world.opened(&mut bridge, "doc");
    world.runtime.block_on(async {
        let connection = world.fake.connect().await.unwrap();
        connection.proxy().hello("other").await.unwrap();
        connection.proxy().remove_file(HOME, b"doc").await.unwrap();
    });
    let saved = save(&mut bridge, "doc", b"mine", &mut known);
    assert_eq!(saved, Err(NotSaved::Deleted));
    assert_eq!(world.there("doc"), None);
}

#[test]
fn after_a_lost_answer_the_save_is_repeated_or_found_done() {
    let world = World::new();
    for (failure, uploads) in [(cut("Upload", 4), 2), (cut("Upload", 4).landed(), 2)] {
        world.put("doc", b"old");
        let mut bridge = world.bridge();
        let mut known = world.opened(&mut bridge, "doc");
        world.fake.clear_calls();
        world.fake.fail_job(failure);
        assert_eq!(save(&mut bridge, "doc", b"mine", &mut known), Ok(()));
        assert_eq!(world.there("doc"), Some(b"mine".to_vec()));
        assert_eq!(world.times("Upload"), uploads);
        assert_eq!(save(&mut bridge, "doc", b"mine again", &mut known), Ok(()));
        assert_eq!(world.there("doc"), Some(b"mine again".to_vec()));
    }
}

#[test]
fn a_save_that_was_cut_before_the_end_is_told_and_leaves_the_old_file() {
    let world = World::new();
    world.put("doc", b"old");
    let mut bridge = world.bridge();
    let mut known = world.opened(&mut bridge, "doc");
    world.fake.fail_job(cut("Upload", 1));
    world.fake.set_chunk_size(1);
    let saved = save(&mut bridge, "doc", b"mine", &mut known);
    assert_eq!(saved, Err(NotSaved::Trouble(Trouble::Unreachable)));
    assert_eq!(world.there("doc"), Some(b"old".to_vec()));
    assert_eq!(save(&mut bridge, "doc", b"mine", &mut known), Ok(()));
}

#[test]
fn a_save_stays_unclear_when_its_repetition_fails() {
    let world = World::new();
    world.put("doc", b"old");
    let mut bridge = world.bridge();
    let mut known = world.opened(&mut bridge, "doc");
    world.fake.fail_job(cut("Upload", 4));
    world
        .fake
        .fail_job(JobFailure::new("Upload", 0, "AuthFailed", "who"));
    let saved = save(&mut bridge, "doc", b"mine", &mut known);
    assert_eq!(saved, Err(NotSaved::Unclear(Trouble::Unreachable)));
    assert_eq!(world.times("Upload"), 2);
}

#[test]
fn an_unclear_save_is_told_from_the_work_of_others_whenever_it_lands() {
    let world = World::new();
    world.put("doc", b"old");
    let mut bridge = world.bridge();
    let mut known = world.opened(&mut bridge, "doc");
    let unclear = |bridge: &mut Bridge, data: &[u8], known: &mut Known| {
        world.fake.fail_job(cut("Upload", data.len() as u64));
        world.fake.fail_job(cut("Upload", data.len() as u64));
        let saved = save(bridge, "doc", data, known);
        assert_eq!(saved, Err(NotSaved::Unclear(Trouble::Unreachable)));
    };
    unclear(&mut bridge, b"mine", &mut known);
    world.put("doc", b"mine");
    world.fake.clear_calls();
    assert_eq!(save(&mut bridge, "doc", b"mine", &mut known), Ok(()));
    assert_eq!(world.times("Upload"), 1);

    unclear(&mut bridge, b"mine, longer", &mut known);
    world.put("doc", b"mine, longer");
    assert_eq!(save(&mut bridge, "doc", b"newest", &mut known), Ok(()));
    assert_eq!(world.there("doc"), Some(b"newest".to_vec()));

    world.put("doc", b"mine, longer");
    let saved = save(&mut bridge, "doc", b"last", &mut known);
    assert_eq!(saved, Err(NotSaved::Changed));
    assert_eq!(world.there("doc"), Some(b"mine, longer".to_vec()));
    known = world.opened(&mut bridge, "doc");

    for theirs in [&b"theirs"[..], b"longer than all that was sent"] {
        unclear(&mut bridge, b"once more", &mut known);
        world.put("doc", theirs);
        let saved = save(&mut bridge, "doc", b"once more", &mut known);
        assert_eq!(saved, Err(NotSaved::Changed));
        assert_eq!(world.there("doc"), Some(theirs.to_vec()));
        known = world.opened(&mut bridge, "doc");
    }
}

#[test]
fn when_the_bridge_goes_away_the_save_is_unclear_and_works_with_the_next_one() {
    let world = World::new();
    world.put("doc", b"old");
    let mut bridge = world.bridge();
    let mut known = world.opened(&mut bridge, "doc");
    world.fake.set_chunk_size(1);
    let mine = vec![b'm'; MANY_STEPS];
    let mut is_first = true;
    let mut progress = |_, _| {
        if std::mem::take(&mut is_first) {
            let fake = world.fake.clone();
            world
                .runtime
                .spawn(async move { fake.disconnect_clients().await });
        }
    };
    let (place, from) = (at("doc"), holding(&mine));
    let saved = bridge.save(&place, &from, &mut known, &Stop::default(), &mut progress);
    assert_eq!(saved, Err(NotSaved::Unclear(Trouble::Unreachable)));
    assert_eq!(world.times("Upload"), 1);
    assert_eq!(world.there("doc"), Some(b"old".to_vec()));
    assert_eq!(bridge.servers(), Err(Trouble::Unreachable));

    world.fake.set_chunk_size(MANY_STEPS);
    let mut bridge = world.bridge();
    assert_eq!(save(&mut bridge, "doc", &mine, &mut known), Ok(()));
    assert_eq!(world.there("doc"), Some(mine));
}

#[test]
fn work_that_is_stopped_ends_and_changes_nothing() {
    let world = World::new();
    world.put("doc", &vec![b'o'; MANY_STEPS]);
    let mut bridge = world.bridge();
    let mut known = world.opened(&mut bridge, "doc");
    world.fake.set_chunk_size(1);

    let stop = Stop::default();
    let mut progress = |_, _| stop.now();
    let from = holding(&vec![b'm'; MANY_STEPS]);
    let saved = bridge.save(&at("doc"), &from, &mut known, &stop, &mut progress);
    assert_eq!(saved, Err(NotSaved::Trouble(Trouble::Stopped)));
    let stop = Stop::default();
    let mut progress = |_, _| stop.now();
    let fetched = bridge.fetch(&at("doc"), &holding(b""), PLENTY, &stop, &mut progress);
    assert_eq!(fetched, Err(Trouble::Stopped));
    let stop = Stop::default();
    let mut progress = |_, _| stop.now();
    let created = bridge.create(&at("copy"), &from, &stop, &mut progress);
    assert_eq!(created, Err(NotSaved::Trouble(Trouble::Stopped)));

    assert_eq!(world.fake.jobs_canceled(), 3);
    assert_eq!(world.names(&mut bridge), ["doc"]);
    assert_eq!(world.there("doc"), Some(vec![b'o'; MANY_STEPS]));
    stop.now();
    assert_eq!(bridge.folder(&at(""), &stop), Err(Trouble::Stopped));
    let server = bridge.servers().unwrap().remove(0);
    assert_eq!(bridge.ways_to_save(&server, &stop), Err(Trouble::Stopped));
}

#[test]
fn a_new_file_appears_whole_and_can_be_saved_again() {
    let world = World::new();
    world.fake.put_dir(HOME, b"Work");
    let mut bridge = world.bridge();
    let mut known = create(&mut bridge, "Work/doc", b"copy").unwrap();
    assert_eq!(world.there("Work/doc"), Some(b"copy".to_vec()));
    assert_eq!(world.times("Rename"), 1);
    assert_eq!(save(&mut bridge, "Work/doc", b"changed", &mut known), Ok(()));
    assert_eq!(world.there("Work/doc"), Some(b"changed".to_vec()));
    let work = bridge.folder(&at("Work"), &Stop::default()).unwrap();
    assert_eq!(work.len(), 1);
}

#[test]
fn a_new_file_never_takes_the_place_of_another_and_cleans_up() {
    let world = World::new();
    world.put("doc", b"theirs");
    let mut bridge = world.bridge();
    assert_eq!(
        create(&mut bridge, "doc", b"copy"),
        Err(NotSaved::Trouble(Trouble::NameTaken))
    );
    assert_eq!(world.there("doc"), Some(b"theirs".to_vec()));
    assert_eq!(
        create(&mut bridge, "Gone/doc", b"copy"),
        Err(NotSaved::Trouble(Trouble::Missing))
    );
    world.fake.fail_job(cut("Upload", 4).landed());
    assert_eq!(
        create(&mut bridge, "copy", b"copy"),
        Err(NotSaved::Trouble(Trouble::Unreachable))
    );
    assert_eq!(world.names(&mut bridge), ["doc"]);
}

#[test]
fn a_part_left_by_an_earlier_try_is_not_in_the_way_wherever_new_files_are_allowed() {
    for level in [Level::Add, Level::ReadAdd, Level::Full] {
        let world = World::new();
        world.runtime.block_on(world.fake.set_access(HOME, Some(level)));
        let mut bridge = world.bridge();
        world.fake.fail_job(cut("Upload", 4).landed());
        world.fake.fail_next("RemoveFile", "ConnectionLost", "cut");
        let created = create(&mut bridge, "copy", b"copy");
        assert_eq!(created, Err(NotSaved::Trouble(Trouble::Unreachable)));
        assert_eq!(world.there("copy"), None);
        assert!(create(&mut bridge, "copy", b"copy").is_ok(), "{level:?}");
        assert_eq!(world.there("copy"), Some(b"copy".to_vec()));
    }
}

#[test]
fn a_file_that_gets_a_new_date_after_a_save_is_still_ours() {
    let world = World::new();
    let mut bridge = world.bridge();
    let mut known = create(&mut bridge, "doc", b"copy").unwrap();
    for text in ["a first change", "a second"] {
        world.fake.set_mtime(HOME, b"doc", 5000);
        assert_eq!(save(&mut bridge, "doc", text.as_bytes(), &mut known), Ok(()));
        assert_eq!(world.there("doc"), Some(text.as_bytes().to_vec()));
    }
}

#[test]
fn a_file_that_is_gone_after_an_unclear_save_is_not_called_deleted() {
    let world = World::new();
    world.put("doc", b"old");
    let mut bridge = world.bridge();
    let mut known = world.opened(&mut bridge, "doc");
    for (error, detail) in [("TargetChanged", "deleted"), ("Unsupported", "")] {
        world.fake.fail_job(cut("Upload", 4));
        let repeated = JobFailure::new("Upload", 0, error, "").detail(detail, None);
        world.fake.fail_job(repeated);
        let saved = save(&mut bridge, "doc", b"mine", &mut known);
        assert_eq!(saved, Err(NotSaved::Unclear(Trouble::Unreachable)), "{error}");
    }
}

#[test]
fn what_is_stopped_before_it_starts_is_never_sent() {
    let world = World::new();
    world.put("doc", b"old");
    let mut bridge = world.bridge();
    let mut known = world.opened(&mut bridge, "doc");
    let (stop, from) = (Stop::default(), holding(b"new"));
    stop.now();
    let saved = bridge.save(&at("doc"), &from, &mut known, &stop, &mut |_, _| ());
    assert_eq!(saved, Err(NotSaved::Trouble(Trouble::Stopped)));
    let created = bridge.create(&at("copy"), &from, &stop, &mut |_, _| ());
    assert_eq!(created, Err(NotSaved::Trouble(Trouble::Stopped)));
    assert_eq!(world.times("Upload"), 0);
    assert_eq!(world.there("doc"), Some(b"old".to_vec()));
    assert_eq!(world.names(&mut bridge), ["doc"]);
}

#[test]
fn an_unclear_save_is_not_repeated_after_a_stop() {
    let world = World::new();
    world.put("doc", b"old");
    let mut bridge = world.bridge();
    let mut known = world.opened(&mut bridge, "doc");
    for _ in 0..10 {
        world.fake.clear_failures();
        world.fake.clear_calls();
        world.fake.fail_job(cut("Upload", 4));
        let stop = Stop::default();
        let mut progress = |_, _| stop.now();
        let from = holding(b"mine");
        let saved = bridge.save(&at("doc"), &from, &mut known, &stop, &mut progress);
        assert!(saved.is_err());
        assert_eq!(world.times("Upload"), 1);
    }
}

#[test]
fn nothing_is_left_in_the_folder_for_passing_files() {
    let world = World::new();
    world.put("doc", b"old");
    let mut bridge = world.bridge();
    let mut known = world.opened(&mut bridge, "doc");
    world.fake.fail_job(cut("Upload", 4).landed());
    assert_eq!(save(&mut bridge, "doc", b"mine", &mut known), Ok(()));
    let left: Vec<_> = fs::read_dir(world.dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(left, ["bridge.sock"]);
}
