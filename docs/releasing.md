# Releasing and verifying a release

## How a release is made

1. Bump `version` in `Cargo.toml`, update `CHANGELOG.md`, merge through a pull request.
2. Create a **signed** tag on the merge commit and push it: `git tag -s vX.Y.Z -m "vX.Y.Z" && git push origin vX.Y.Z`.
3. The `release` workflow (`.github/workflows/release.yml`) checks the tag against `Cargo.toml`, runs the tests, packages the crate, writes a CycloneDX SBOM, attests the build, publishes to crates.io with trusted publishing (no token is stored in this repository) and attaches the `.crate` and `sbom.json` to the GitHub release.

Running the workflow by hand (`workflow_dispatch`) is a dry run: it builds and packages but publishes nothing.

## Verify a release

- Provenance: `gh attestation verify garmin-connect-X.Y.Z.crate --repo nunenuh/garmin-connect-rs` (download the crate from the GitHub release or from crates.io).
- Tag signature: `git verify-tag vX.Y.Z` after importing the maintainer's public key.
- Contents: `cargo package --list` on the tag lists what crates.io received; `sbom.json` lists every dependency and its version.

## Release notes

Copy `.github/release-notes-template.md` into the GitHub release and fill each section.
