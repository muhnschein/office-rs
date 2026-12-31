# SPDX-License-Identifier: LGPL-2.1-or-later

CARGO ?= cargo
SDK_IMAGE ?= mirror.gcr.io/coderus/sailfishos-platform-sdk-aarch64:5.2.0.15@sha256:e5f7596d14502746b308c3dde36f65fc25d7f76c45a01acaed56a1f55b76f592
TARGET ?= SailfishOS-5.2.0.15-aarch64
export SDK_IMAGE TARGET

LUPDATE ?= lupdate -silent -locations none -no-obsolete
LRELEASE ?= lrelease
export LUPDATE LRELEASE

export QT_QPA_PLATFORM ?= offscreen

.PHONY: engines check fmt-check comments-check notices-check version-check changelog-check translations translations-check qml-check shell-check clippy rustdoc-check test ci-scripts-check coverage mutants-diff mutants-paths fuzz realfiles realfiles-phone rpm check-rpm clean

engines:
	./tools/engines.sh

check: fmt-check comments-check notices-check version-check changelog-check translations-check qml-check shell-check clippy rustdoc-check test

fmt-check:
	$(CARGO) fmt -- --check

comments-check:
	python3 tools/no_comments_test.py
	python3 tools/no_comments.py

notices-check: engines
	python3 tools/third_party_notices_test.py

version-check:
	./tools/version-check.sh

changelog-check:
	python3 tools/changelog_test.py
	python3 tools/changelog.py --check

translations:
	$(LUPDATE) qml -ts translations/*.ts

translations-check:
	./tools/translations-check.sh

qml-check:
	git ls-files -z '*.qml' '*.js' | xargs -0 qmllint

shell-check:
	git ls-files -z '*.sh' | xargs -0 shellcheck

clippy: engines
	$(CARGO) clippy --locked --workspace --all-targets -- -D warnings

rustdoc-check: engines
	RUSTDOCFLAGS="-D warnings" $(CARGO) doc --locked --workspace --no-deps

test: engines
	@if command -v cargo-nextest > /dev/null 2>&1; then \
		$(CARGO) nextest run --locked --workspace; \
	else \
		echo "test: cargo-nextest not installed, running cargo test (install-host-deps.sh nextest)"; \
		$(CARGO) test --locked --workspace; \
	fi

ci-scripts-check:
	./tools/engines_test.sh
	./tools/realfiles_test.sh
	./tools/ci/changes-test.sh
	./tools/ci/passed-test.sh
	./tools/ci/local-build-test.sh
	./tools/ci/verify-rpm-test.sh
	./tools/ci/fuzz-test.sh
	./tools/ci/codeql-query-tests-test.sh
	./tools/ci/apt-install-selftest.sh
	./tools/ci/memory-cap-selftest.sh

coverage: engines
	mkdir -p coverage
	$(CARGO) llvm-cov --locked --workspace --lcov --output-path coverage/lcov.info
	python3 -m coverage run --data-file=coverage/python.data --include='tools/*' tools/no_comments_test.py
	python3 -m coverage run --append --data-file=coverage/python.data --include='tools/*' tools/third_party_notices_test.py
	python3 -m coverage run --append --data-file=coverage/python.data --include='tools/*' tools/changelog_test.py
	python3 -m coverage xml --data-file=coverage/python.data -o coverage/python.xml

MUTANTS_DIFF ?= mutants.diff
MUTANTS_PATHS = crates/office-core/src crates/keep/src crates/servers/src
MUTANTS_ARGS = --gitignore false --no-shuffle -j 4 --timeout 300 --test-tool nextest -p office-core -p keep -p servers --in-diff $(MUTANTS_DIFF)

mutants-diff: engines
	@test -s $(MUTANTS_DIFF) || { echo "mutants-diff: nothing to mutate in $(MUTANTS_DIFF)"; exit 0; }; \
	CARGO_INCREMENTAL=1 CARGO_PROFILE_DEV_DEBUG=none NEXTEST_PROFILE=mutants $(CARGO) mutants $(MUTANTS_ARGS)

mutants-paths:
	@echo $(MUTANTS_PATHS)

FUZZ_SECONDS ?= 60

fuzz: engines
	./tools/ci/fuzz.sh $(FUZZ_SECONDS)

REALFILES = target/realfiles
SDK_CROSS_DIR ?= build-sdk-cross

realfiles: engines
	./tools/realfiles.sh $(REALFILES)/files
	mkdir -p $(REALFILES)/pictures
	CARGO_PROFILE_RELEASE_LTO=off $(CARGO) run --release --locked -p realfiles -- \
		all tests/realfiles/manifest.tsv $(REALFILES)/files $(REALFILES)/pictures

realfiles-phone: engines
	./tools/ci/lift-sdk.sh "$(SDK_IMAGE)" "$(TARGET)" $(SDK_CROSS_DIR)
	./tools/ci/cross-build.sh $(SDK_CROSS_DIR) prebuilt realfiles

rpm: engines
	./tools/ci/build-rpm.sh

check-rpm:
	./tools/ci/check-rpm.sh

clean:
	$(CARGO) clean
	rm -rf coverage mutants.out* RPMS prebuilt build-sdk-cross
