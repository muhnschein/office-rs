// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::manifest::Entry;
use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::thread;
use std::time::Duration;

const TOOL_FAILED: i32 = 2;
pub const CRASH: &str = "crash";
pub const TIMEOUT: &str = "timeout";
pub const HEADER: &str = "verdict\texpected\tresult\topen ms\tpaint ms\tpeak MiB\tpages\tname";
const NO_NUMBERS: &str = "\t-\t-\t-\t-";

#[derive(Debug)]
pub struct Run<'a> {
    pub program: &'a Path,
    pub files: &'a Path,
    pub pictures: Option<&'a Path>,
    pub limit: Duration,
}

impl Run<'_> {
    pub fn all(&self, entries: &[Entry], mut say: impl FnMut(&str)) -> std::io::Result<usize> {
        if let Some(pictures) = self.pictures {
            std::fs::create_dir_all(pictures)?;
        }
        let mut wrong = 0_usize;
        say(HEADER);
        for entry in entries {
            let line = self
                .one(entry)
                .map_err(|error| std::io::Error::new(error.kind(), format!("{}: {error}", entry.name)))?;
            let as_expected = line.split('\t').next() == Some(entry.expected.as_str());
            wrong = wrong.saturating_add(usize::from(!as_expected));
            let verdict = if as_expected { "ok" } else { "WRONG" };
            say(&format!("{verdict}\t{}\t{line}\t{}", entry.expected, entry.name));
        }
        say(&format!("{} files, {wrong} not as expected", entries.len()));
        Ok(wrong)
    }

    fn one(&self, entry: &Entry) -> std::io::Result<String> {
        let mut command = Command::new(self.program);
        command.arg("one").arg(self.files.join(&entry.name));
        if let Some(pictures) = self.pictures {
            let picture = pictures.join(format!("{}.png", entry.name));
            if picture.exists() {
                std::fs::remove_file(&picture)?;
            }
            command.arg(picture);
        }
        let child = command.stdin(Stdio::null()).stdout(Stdio::piped()).spawn()?;
        watch(child, self.limit)
    }
}

fn watch(mut child: Child, limit: Duration) -> std::io::Result<String> {
    let (tell, said) = channel();
    if let Some(mut stdout) = child.stdout.take() {
        thread::spawn(move || {
            let mut text = String::new();
            let read = stdout.read_to_string(&mut text);
            tell.send(read.map(|_| text)).unwrap_or_default();
        });
    }
    let said = said.recv_timeout(limit);
    if matches!(said, Err(RecvTimeoutError::Timeout)) {
        child.kill()?;
        child.wait()?;
        return Ok(format!("{TIMEOUT}{NO_NUMBERS}"));
    }
    let status = child.wait()?;
    if status.code() == Some(TOOL_FAILED) {
        return Err(std::io::Error::other("the tool failed, not the file"));
    }
    match said {
        Ok(Ok(text)) if status.success() && !text.is_empty() => Ok(text.trim_end().to_owned()),
        _ => Ok(format!("{CRASH}{NO_NUMBERS}")),
    }
}
