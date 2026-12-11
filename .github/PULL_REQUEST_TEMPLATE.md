<!-- Thanks! Read CONTRIBUTING.md first. Never paste tokens, passwords or personal data. -->

## What and why

<!-- What changes, and why. Link the issue. -->

## Checks

- [ ] `cargo fmt --check`, `cargo clippy --all-targets [--all-features] -- -D warnings`
- [ ] `cargo test` and `cargo test --all-features`
- [ ] A test that fails without the change (a request test for a read; verb, path, query, body, error and empty answer for a write)
- [ ] Doc comments on new public items; `CHANGELOG.md` updated; `docs/stability.md` if a public type changed
- [ ] `python3 tools/gen_method_docs.py` run if a method was added or its doc changed

## Writes only

- [ ] The write is behind `unverified-writes`, or I ran it on a real account, read it back, reverted it and read it back again (statuses and key names below, not values)

<!-- What you saw on a real account, if you ran one: -->
