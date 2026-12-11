# Contributing to garmin-connect-rs

Thanks for wanting to help. This crate is a Rust client for Garmin Connect, ported from the
JavaScript library [`garmin-connect`](https://github.com/Pythe1337N/garmin-connect) 1.6.2, with
extensions beyond it. It talks to endpoints Garmin does not document, so most contributions are
one of three things: a bug report with what Garmin really answered, a new read or write, or a
fix for something Garmin changed.

By taking part you agree to the [Code of Conduct](CODE_OF_CONDUCT.md). To report a security
problem, read [SECURITY.md](SECURITY.md) first and do not open a public issue.

## Before you start

- **Look first.** [`docs/reads.md`](docs/reads.md), [`docs/writes.md`](docs/writes.md) and
  [`docs/endpoints.md`](docs/endpoints.md) list what exists; the [guide](docs/guide.md) shows how
  the pieces fit; [`docs/architecture.md`](docs/architecture.md) says where code lives.
- **Open an issue for anything bigger than a fix**, so we can agree on the shape before you write
  it. A new method needs the endpoint, an example of a real answer (key names and kinds, no
  personal values), and whether it reads or writes.
- **Never paste real data.** Tokens, passwords, the contents of `oauth1_token.json` or
  `oauth2_token.json`, a display name, a profile id, GPS tracks or health numbers do not belong in
  an issue, a pull request, a test or a fixture. Use made-up values (`OT1`, `AT1`,
  `test-display`).

## Set up

You need a stable Rust toolchain; the minimum supported version is **1.88** (`rust-version` in
`Cargo.toml`, checked by CI).

```sh
git clone https://github.com/nunenuh/garmin-connect-rs
cd garmin-connect-rs
cargo test                     # the default features
cargo test --all-features      # also the `unverified-writes` feature
```

The tests use a fake Garmin server (`wiremock`) and the captures in `tests/golden/`, so they need
no account and no network. They are many small test files, so the first build takes a few
minutes.

## What a pull request needs

Run these; CI runs the same ones (Linux, macOS and Windows for the tests):

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo clippy --all-targets --all-features -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features
cargo test && cargo test --all-features
cargo deny check               # licences, advisories, sources (cargo install cargo-deny)
```

And:

- **A test for what you changed.** A read needs a fake-server test for its path, query and answer.
  A write needs one for its verb, path, query, body bytes, error and empty answer. A bug fix needs
  a test that fails without the fix.
- **Doc comments on every public item** (`missing_docs` is on). A method's doc says what it sends,
  its limits, and how it was checked: `Checked against a real account` only if it was, otherwise
  say so.
- **A line in [`CHANGELOG.md`](CHANGELOG.md)** under "Unreleased", and a note in
  [`docs/stability.md`](docs/stability.md) if a public type changed.
- **Small commits** with the usual prefix (`feat:`, `fix:`, `docs:`, `test:`, `chore:`, `ci:`).
- **No `unsafe`** (it is forbidden), no new dependency without a reason in the pull request, and
  no `#[allow]` without a `reason`.

`docs/reads.md` and `docs/writes.md` are generated from the doc comments:
`python3 tools/gen_method_docs.py`.

## Writes and real accounts

A write changes someone's real data. This project holds writes to a higher bar:

- A new write starts behind the `unverified-writes` cargo feature, which is outside the semver
  promise.
- It leaves the feature only after it has been run against a real account that you can spare:
  write, read back, revert, read back again. `examples/writes_check.rs` is the harness for that
  (read its header; it refuses to run without an explicit environment variable). Report what you
  saw in the pull request: statuses and key names, not values.
- Garmin often answers `2xx` to a call that did nothing. Judge a write by reading the data back,
  not by the status.

## The captures

`tools/golden/` runs the JavaScript library 1.6.2 against a local fake server and records what
it sends, so the Rust port can be compared byte for byte. It never contacts Garmin. To refresh a
capture: `cd tools/golden && npm ci && node capture.mjs` (Node 22). See its README.

## Releases

Maintainers release. A release updates the README and the CHANGELOG, tags `vX.Y.Z`, publishes to
crates.io, and checks the published version. The semver promise for 1.x is in
[`docs/stability.md`](docs/stability.md).

## Questions

Use GitHub Discussions if they are enabled, otherwise an issue labelled `question`. See
[SUPPORT.md](SUPPORT.md).
