// SPDX-License-Identifier: LGPL-2.1-or-later
#![no_main]

use libfuzzer_sys::fuzz_target;
use office_core::recent::{parse, to_json, MOST_FILES};

fuzz_target!(|bytes: &[u8]| {
    let files = parse(bytes, |_| false);
    assert!(files.len() <= MOST_FILES);
    let again = parse(to_json(&files).as_bytes(), |_| false);
    assert_eq!(again.len(), files.len());
});
