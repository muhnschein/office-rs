// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::unwrap_used
)]
use realfiles::manifest::Entry;
use realfiles::run::Run;
use std::path::Path;
use std::process::{Command, Output};
use std::time::Duration;
use tempfile::TempDir;

const HANG: Duration = Duration::from_mins(2);
const CALIBRI: usize = 749;
const CAMBRIA: usize = 791;
const DOCUMENTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/documents");
const CHILD: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/child.sh");

fn entries(expected: &[(&str, &str)]) -> Vec<Entry> {
    expected
        .iter()
        .map(|(name, expected)| Entry {
            name: (*name).to_owned(),
            expected: (*expected).to_owned(),
        })
        .collect()
}

fn with_stub(limit: Duration, expected: &[(&str, &str)]) -> (usize, Vec<String>) {
    with_pictures(limit, None, expected)
}

fn with_pictures(
    limit: Duration,
    pictures: Option<&Path>,
    expected: &[(&str, &str)],
) -> (usize, Vec<String>) {
    let run = Run {
        program: Path::new(CHILD),
        files: Path::new("/nowhere"),
        pictures,
        limit,
    };
    let mut lines = Vec::new();
    let wrong = run.all(&entries(expected), |line| lines.push(line.to_owned()));
    (wrong.unwrap(), lines)
}

fn tool(files: &Path, pictures: &Path, expected: &[(&str, &str)]) -> Output {
    let manifest = pictures.join("manifest");
    let lines: Vec<String> = expected
        .iter()
        .map(|(name, expected)| format!("{name}\t{expected}\tsum\tMIT\turl\ttext\n"))
        .collect();
    std::fs::write(&manifest, lines.concat()).unwrap();
    Command::new(env!("CARGO_BIN_EXE_realfiles"))
        .args([Path::new("all"), &manifest, files, pictures])
        .output()
        .unwrap()
}

#[test]
fn documents_are_opened_and_painted_like_in_the_app() {
    let work = TempDir::new().unwrap();
    let expected = [
        ("letter.docx", "shown"),
        ("budget.xlsx", "shown"),
        ("talk.pptx", "shown"),
        ("locked.xlsx", "locked"),
    ];
    let output = tool(Path::new(DOCUMENTS), work.path(), &expected);
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(output.status.success(), "{text}");
    for line in text.lines().filter(|line| line.contains("\tshown\tshown\t")) {
        let numbers: Vec<u64> = line
            .split('\t')
            .skip(3)
            .take(4)
            .map(|n| n.parse().unwrap())
            .collect();
        assert!(numbers[2] > 0 && numbers[3] > 0, "peak memory and pages: {line}");
    }
    for name in ["letter.docx", "budget.xlsx", "talk.pptx"] {
        let bytes = std::fs::read(work.path().join(format!("{name}.png"))).unwrap();
        assert!(bytes.starts_with(b"\x89PNG"), "{name}");
    }
    assert!(!work.path().join("locked.xlsx.png").exists());
}

fn line_widths(picture: &Path) -> Vec<usize> {
    let file = std::io::BufReader::new(std::fs::File::open(picture).unwrap());
    let mut reader = png::Decoder::new(file).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let frame = reader.next_frame(&mut pixels).unwrap();
    let depth = frame.color_type.samples();
    let ink = |row: &[u8]| {
        let mut inked = row.chunks(depth).enumerate().filter(|(_, pixel)| pixel[0] < 128);
        let first = inked.next()?.0;
        Some((first, inked.next_back().map_or(first, |(last, _)| last)))
    };
    let rows: Vec<_> = pixels.chunks(frame.line_size).map(ink).collect();
    let lines = rows.split(Option::is_none).filter(|line| !line.is_empty());
    let width = |line: &[Option<(usize, usize)>]| {
        let left = line.iter().flatten().map(|ink| ink.0).min().unwrap();
        line.iter().flatten().map(|ink| ink.1).max().unwrap() - left
    };
    lines.map(width).collect()
}

#[test]
fn letters_are_as_wide_as_in_the_app() {
    let work = TempDir::new().unwrap();
    let output = tool(Path::new(DOCUMENTS), work.path(), &[("fonts.docx", "shown")]);
    assert!(output.status.success());
    let widths = line_widths(&work.path().join("fonts.docx.png"));
    let near = |line: usize, wanted: usize| widths[line].abs_diff(wanted) <= 2;
    assert!(near(0, CALIBRI) && near(1, CAMBRIA), "{widths:?}");
}

#[test]
fn files_that_do_not_open_as_expected_fail_the_run() {
    let work = TempDir::new().unwrap();
    std::fs::write(work.path().join("noise.docx"), "no document").unwrap();
    let expected = [
        ("noise.docx", "damaged"),
        ("missing.docx", "shown"),
        ("noise.txt", "shown"),
    ];
    let output = tool(work.path(), work.path(), &expected);
    let text = String::from_utf8(output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert!(text.contains("ok\tdamaged\tdamaged\t"), "{text}");
    assert!(text.contains("WRONG\tshown\tmissing\t"), "{text}");
    assert!(text.ends_with("3 files, 2 not as expected\n"), "{text}");
}

#[test]
fn a_wrong_call_is_told_apart_from_a_wrong_file() {
    let status = |arguments: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_realfiles"))
            .args(arguments)
            .output();
        output.unwrap().status.code()
    };
    assert_eq!(status(&[]), Some(2));
    assert_eq!(status(&["all", "/nowhere/manifest", "/nowhere"]), Some(2));
}

#[test]
fn a_crash_is_recorded_and_the_next_file_still_runs() {
    let expected = [
        ("crash.docx", "shown"),
        ("late-crash.docx", "shown"),
        ("silent.docx", "shown"),
        ("good.docx", "shown"),
    ];
    let (wrong, lines) = with_stub(HANG, &expected);
    assert_eq!(wrong, 3);
    for line in &lines[1..4] {
        assert!(line.starts_with("WRONG\tshown\tcrash\t"), "{line}");
    }
    assert_eq!(lines[4], "ok\tshown\tshown\t5\t6\t70\t8\tgood.docx");
}

#[test]
fn a_picture_that_cannot_be_written_is_the_tools_failure() {
    let output = Command::new(env!("CARGO_BIN_EXE_realfiles"))
        .args(["one", &format!("{DOCUMENTS}/letter.docx"), "/nowhere/letter.png"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert_ne!(output.stderr.len(), 0);
}

#[test]
fn a_failure_of_the_tool_ends_the_run_and_names_the_file() {
    let run = Run {
        program: Path::new(CHILD),
        files: Path::new("/nowhere"),
        pictures: None,
        limit: HANG,
    };
    let mut lines = Vec::new();
    let expected = entries(&[("good.docx", "shown"), ("no-room.docx", "shown")]);
    let error = run
        .all(&expected, |line| lines.push(line.to_owned()))
        .unwrap_err();
    assert!(error.to_string().starts_with("no-room.docx: "), "{error}");
    assert_eq!(lines.len(), 2);
}

#[test]
fn a_crash_leaves_no_picture_of_an_earlier_run() {
    let work = TempDir::new().unwrap();
    let pictures = work.path().join("not/there/yet");
    let run = || with_pictures(HANG, Some(&pictures), &[("crash.docx", "shown")]);
    assert_eq!(run().0, 1);
    let picture = pictures.join("crash.docx.png");
    std::fs::write(&picture, "earlier").unwrap();
    assert_eq!(run().0, 1);
    assert!(!picture.exists());
}

#[test]
fn a_panic_the_engine_would_catch_is_a_crash() {
    const INSIDE: &str = "REALFILES_TEST_PANIC";
    if std::env::var_os(INSIDE).is_some() {
        realfiles::look::crash_on_panic();
        let caught = std::panic::catch_unwind(|| assert!(std::env::var_os(INSIDE).is_none()));
        assert!(caught.is_err());
        return;
    }
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "a_panic_the_engine_would_catch_is_a_crash"])
        .env(INSIDE, "1")
        .output()
        .unwrap();
    assert!(!output.status.success());
}

#[test]
fn a_file_that_never_ends_is_stopped_and_the_next_one_still_runs() {
    let (wrong, lines) = with_stub(
        Duration::from_millis(50),
        &[("hang.docx", "shown"), ("hang.xlsx", "timeout")],
    );
    assert_eq!(wrong, 1);
    assert_eq!(lines[1], "WRONG\tshown\ttimeout\t-\t-\t-\t-\thang.docx");
    assert_eq!(lines[2], "ok\ttimeout\ttimeout\t-\t-\t-\t-\thang.xlsx");
}
