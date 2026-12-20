# The checks every change to argenv passes, declared once (backlog checks-declared-once, decision
# 2026-12-09-checks-declared-once). There is one target per job that main's branch protection
# requires (and land-check-records, whose job it does not require yet), and each CI job runs only
# its own target, so the required check names stay as they are.
# land-check is all of them but land-check-msrv, which waits on a toolchain land can fetch (below).
#
# Tools the checks download (lychee, nushell, ocoeco) are pinned with their sha256 and kept under the cache,
# one folder per pin, never in ~/.local/bin. A binary cargo builds is under $${CARGO_TARGET_DIR:-target}.
# argenv tracks no Cargo.lock (it is a library), so cargo runs without --locked, and no check here
# writes a tracked file.

MSRV := 1.75
LYCHEE := 0.24.2
LYCHEE_SHA256 := 73657a111819a30c47c08352896796f23d64e4eb2b3ed39b6d32149241566fc5
NU := 0.116.1
NU_SHA256 := 13ef75df08df30f8d7b031df538e82a52c6e74ce839b1a9091c3a3f1969c3742

OCOECO := 0.82.2
OCOECO_SHA256 := ea3007e302f18da5a566d7c211368ce44bbe021bf27e5b78b5a7c79e6a2df112

TOOLS := $(or $(XDG_CACHE_HOME),$(HOME)/.cache)/argenv/tools/lychee-$(LYCHEE)-nu-$(NU)
OCOECO_DIR := $(or $(XDG_CACHE_HOME),$(HOME)/.cache)/argenv/tools/ocoeco-$(OCOECO)
export PATH := $(TOOLS):$(PATH)

.PHONY: land-check land-check-build land-check-msrv land-check-conformance land-check-integration land-check-records host-shells

land-check: land-check-records land-check-build land-check-conformance land-check-integration

# CI job "records read as the harvest reads them" (not yet one main's protection requires): oco/'s
# tables against ocoeco's shared format, every link pointing at a row that exists.
land-check-records: $(OCOECO_DIR)/ocoeco
	$(OCOECO_DIR)/ocoeco check

$(OCOECO_DIR)/ocoeco:
	rm -rf $(OCOECO_DIR)/download
	mkdir -p $(OCOECO_DIR)/download
	curl --fail --silent --show-error --location --retry 5 --retry-delay 3 --max-time 180 -o $(OCOECO_DIR)/download/ocoeco.tar.gz https://github.com/open-commons-observatory/ocoeco/releases/download/ocoeco-v$(OCOECO)/ocoeco-v$(OCOECO)-x86_64-unknown-linux-musl.tar.gz
	echo '$(OCOECO_SHA256)  $(OCOECO_DIR)/download/ocoeco.tar.gz' | sha256sum -c -
	tar xzf $(OCOECO_DIR)/download/ocoeco.tar.gz -C $(OCOECO_DIR)/download
	install $(OCOECO_DIR)/download/ocoeco-v$(OCOECO)-x86_64-unknown-linux-musl/ocoeco $@

# CI job "build, test, lint".
land-check-build: $(TOOLS)/lychee host-shells
	cargo fmt --all -- --check
	@# Relative links in the documentation point at files that exist (offline: no URL is fetched).
	lychee --offline --no-progress --exclude-path '^\./target/' --exclude-path '^\./brainstorms/' --exclude-path '(^|/)CHANGELOG\.md$$' .
	@# --all-targets so a lint that only fires in a test or an example is still a lint.
	cargo clippy --workspace --all-features --all-targets -- -D warnings
	@# --all-targets is every target that can hold a test (never --examples, which restricts cargo to
	@# the examples). The generators emit shell code, so they are tested in the real shells, and a
	@# missing shell fails the tests rather than skipping them.
	ARGENV_REQUIRE_SHELLS=1 cargo test --workspace --all-features --all-targets
	@# --all-targets does not include documentation tests.
	cargo test --workspace --all-features --doc
	RUSTDOCFLAGS='-D warnings' cargo doc --no-deps -p argenv -p argenv-resolve --all-features

# CI job "minimum supported Rust version": the workspace builds with the rust-version Cargo.toml
# declares, with that rustc - CI's job installs it (dtolnay/rust-toolchain@1.75.0); any other is
# refused rather than built with. Not yet part of land-check: land fetches only the toolchain a tree
# pins in rust-toolchain.toml, and this host has no rustup. It joins land-check once ideal-agent
# backlog toolchain-fetch-command lands (decision 2026-12-09-checks-declared-once).
land-check-msrv:
	grep -q '^rust-version = "$(MSRV)"' Cargo.toml
	@rustc --version | grep -q '^rustc $(MSRV)\.' || { echo "land-check-msrv: needs rustc $(MSRV) (CI's msrv job installs it); this one is: $$(rustc --version)" >&2; exit 1; }
	cargo build --workspace --all-features

# CI job "independent schema conformance": cargo test asserts what the schema claims; this asserts
# what boon, a foreign JSON Schema engine, does with it (crates/argenv-cli/tests/conformance.rs; the
# build job's cargo test runs it too, this target gives a failure its own check name).
land-check-conformance:
	cargo test -p argenv-cli --all-features --test conformance

# CI job "mock program integration tests": the build job's tests run this file too; on its own a
# failure reads as a feature regressed in a running program, not a unit assertion.
land-check-integration:
	cargo test -p argenv-resolve --test integration

# The shells the generator tests run in. On a GitHub runner they are installed (only what the tests
# run: groff-base, not groff and its 40 recommends; retries and a timeout so a stalled mirror fails);
# elsewhere they are the host's, and one missing stops here by name. nushell is not packaged for
# Ubuntu: it is the pinned download under the cache, on both sides.
host-shells: $(TOOLS)/nu
ifeq ($(GITHUB_ACTIONS),true)
	sudo apt-get -o Acquire::Retries=3 -o Acquire::http::Timeout=30 update
	sudo apt-get -o Acquire::Retries=3 -o Acquire::http::Timeout=30 install -y --no-install-recommends fish zsh groff-base
endif
	@command -v fish >/dev/null || { echo "host-shells: fish is not installed" >&2; exit 1; }
	@command -v zsh >/dev/null || { echo "host-shells: zsh is not installed" >&2; exit 1; }
	@command -v groff >/dev/null || { echo "host-shells: groff is not installed" >&2; exit 1; }
	nu --version

$(TOOLS)/lychee:
	rm -rf $(TOOLS)/download-lychee
	mkdir -p $(TOOLS)/download-lychee
	curl --fail --silent --show-error --location --retry 5 --retry-delay 3 --max-time 180 -o $(TOOLS)/download-lychee/lychee.tar.gz https://github.com/lycheeverse/lychee/releases/download/lychee-v$(LYCHEE)/lychee-x86_64-unknown-linux-musl.tar.gz
	echo '$(LYCHEE_SHA256)  $(TOOLS)/download-lychee/lychee.tar.gz' | sha256sum -c -
	tar xzf $(TOOLS)/download-lychee/lychee.tar.gz -C $(TOOLS)/download-lychee
	install $(TOOLS)/download-lychee/lychee-x86_64-unknown-linux-musl/lychee $@

$(TOOLS)/nu:
	rm -rf $(TOOLS)/download-nu
	mkdir -p $(TOOLS)/download-nu
	curl --fail --silent --show-error --location --retry 5 --retry-delay 3 --max-time 180 -o $(TOOLS)/download-nu/nu.tar.gz https://github.com/nushell/nushell/releases/download/$(NU)/nu-$(NU)-x86_64-unknown-linux-musl.tar.gz
	echo '$(NU_SHA256)  $(TOOLS)/download-nu/nu.tar.gz' | sha256sum -c -
	tar xzf $(TOOLS)/download-nu/nu.tar.gz -C $(TOOLS)/download-nu
	install $(TOOLS)/download-nu/nu-$(NU)-x86_64-unknown-linux-musl/nu $@
