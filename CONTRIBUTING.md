# Contributing

Bug reports and pull requests are welcome. Please open an issue before you
start on anything large.

- [AGENTS.md](AGENTS.md) says how work is done here, for people and coding
  agents alike.
- [doc/CONTRIBUTING-CODE.md](doc/CONTRIBUTING-CODE.md) has the code
  conventions and the layout.

On Ubuntu 24.04, `./tools/ci/install-host-deps.sh nextest cross` installs what
the checks and the package build need. Install
[rustup](https://rustup.rs) with its stable toolchain first, and Docker if you
want to build the package. `make check` runs the checks. `make rpm` and `make check-rpm` build and test the Sailfish OS package;
they need Docker and about 15 GB of disk for the Sailfish SDK.

Contributions are accepted under the project's licence, LGPL-2.1-or-later.
Please don't copy code from FjordOffice: it is under the AGPL.
