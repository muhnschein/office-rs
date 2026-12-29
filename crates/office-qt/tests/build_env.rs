// SPDX-License-Identifier: LGPL-2.1-or-later

#[test]
fn cargo_names_one_qmake_for_every_build_script() {
    assert!(std::env::var_os("QMAKE").is_some());
}
