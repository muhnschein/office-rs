// SPDX-License-Identifier: LGPL-2.1-or-later
use realfiles::run::Run;
use realfiles::{heap, look, manifest};
use std::error::Error;
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

const LIMIT: Duration = Duration::from_mins(2);
const USAGE: &str = "usage: realfiles all MANIFEST FILES [PICTURES]\n       realfiles one FILE [PICTURE]";

#[global_allocator]
static HEAP: heap::CountingHeap = heap::CountingHeap;

#[allow(clippy::print_stderr)]
fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match run(&arguments) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("realfiles: {error}");
            ExitCode::from(2)
        }
    }
}

#[allow(clippy::print_stdout)]
fn run(arguments: &[&str]) -> Result<bool, Box<dyn Error>> {
    match arguments {
        ["one", file, picture @ ..] if picture.len() <= 1 => {
            let picture = picture.first().map(Path::new);
            look::crash_on_panic();
            look::use_the_apps_fonts()?;
            println!("{}", look::look(Path::new(file), picture)?.to_line());
            Ok(true)
        }
        ["all", manifest, files, pictures @ ..] if pictures.len() <= 1 => {
            let entries = manifest::read(&std::fs::read_to_string(manifest)?)?;
            let program = std::env::current_exe()?;
            let run = Run {
                program: &program,
                files: Path::new(files),
                pictures: pictures.first().map(Path::new),
                limit: LIMIT,
            };
            Ok(run.all(&entries, |line| println!("{line}"))? == 0)
        }
        _ => Err(USAGE.into()),
    }
}
