# Verifying an RPM

Same commit, same RPM, byte for byte. Check one:

```
$ git clone https://github.com/muhnschein/office-rs.git
$ cd office-rs
$ tools/verify-rpm.sh --ref <commit> harbour-office-rs-<version>-1.aarch64.rpm
```

`<commit>`: full hash, branch or tag the RPM was built from. CI artifact `harbour-office-rs-aarch64` of a push to `main`: that push's commit. Of a pull request: the merge commit CI built, named in the RPM job's checkout step (`refs/pull/<number>/merge` moves when pull request or `main` does). Several RPMs: one run, a line each, exit is the worst. Build once, check later: `tools/rebuild-rpm.sh --ref <commit> <dir>`, then `tools/verify-rpm.sh --rebuilt <dir> <rpm>...`.

Needs Linux on x86_64, git, Python 3, Docker, i386 C library (Ubuntu: `libc6-i386`; SDK's compiler is an i486 program), rustup. First run pulls SDK image (~13 GB unpacked, where Docker keeps images). Builds in a fresh clone under `~/.cache/office-rs-verify`, never in your tree; checks for free space first. Elsewhere: `REBUILD_WORKDIR=/some/big/disk tools/verify-rpm.sh …`.

| Result | Exit | Meaning |
|---|---|---|
| `VERIFIED` | 0 | Same file as the rebuild. |
| `SAME FILES` | 1 | Every file, mode, owner, link, install script and dependency matches; rest of packaging (build time, file dates, host, signature) differs. |
| `DIFFERENT` | 2 | Files differ. Please open an issue with the output. |
| | 3 | Couldn't check (no Docker, no such commit, build failed). |

## What makes it reproducible

- Package build time and file dates: commit's time (`SOURCE_DATE_EPOCH`, set by `tools/ci/build-rpm.sh`); build host fixed (spec).
- Built from a copy of the tracked files without `.git`: mb2 takes version from spec, not from git tags.
- Build paths: `tools/ci/cross-build.sh` maps lifted SDK and cargo home to `/sdk`, `/cargo` (rustc `--remap-path-prefix`, gcc `-ffile-prefix-map`); cargo names the workspace's own sources, engines included, relative to the checkout. `third_party/cpp_common` names rust-cpp's callback table after the crate's build folder, not its full path.
- Build environment: SDK image pinned by digest (`Makefile` `SDK_IMAGE`: cross compiler, sysroot, Qt, rpm); Rust pinned (`rust-toolchain.toml`).
- Inputs pinned: `Cargo.lock` (crates by checksum), `engines/pins` (engines by commit) plus `engines/patches`, `third_party/` in the tree.

CI job "RPM rebuild from a fresh clone" runs `tools/rebuild-rpm.sh` beside the RPM job: other runner, path, cargo home, time zone, umask, time. Then "RPM rebuilds byte for byte" compares both packages. Both run only in a CI run started by hand (Actions → CI → Run workflow), not on pull requests or pushes to `main`; release needs one on the release commit.

## What it doesn't cover

- Sailfish SDK's compiler and libraries: upstream's image (`coderus/sailfishos-platform-sdk-aarch64`), trusted as is.
- Rust's compiler and standard library: rustup's downloads, trusted as is.
