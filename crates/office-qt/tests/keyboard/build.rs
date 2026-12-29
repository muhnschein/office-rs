// SPDX-License-Identifier: LGPL-2.1-or-later
use std::env::{var, VarError};

fn main() -> Result<(), VarError> {
    let mut config = cpp_build::Config::new();
    for flag in var("DEP_QT_COMPILE_FLAGS")?.split_terminator(';') {
        config.flag(flag);
    }
    config.include(var("DEP_QT_INCLUDE_PATH")?).build("src/lib.rs");
    println!("cargo:rerun-if-changed=src");
    Ok(())
}
