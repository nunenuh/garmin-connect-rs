# Security policy

## Reporting a vulnerability

Please **do not open a public issue** for a security problem.

Use GitHub's private reporting: on the repository, go to **Security**, then **Report a
vulnerability** ([direct link](https://github.com/nunenuh/garmin-connect-rs/security/advisories/new)).
Say what you found, what it needs to be exploited, and which version of the crate it affects. If
you can, include a small program that shows it, using made-up values.

We aim to answer within a week. A fix is made in private, released as a patch version, and
announced with a CVE or a RustSec advisory where it applies.

## What counts

This crate handles a Garmin account's password and OAuth tokens, writes token files and sends
requests to Garmin. These are in scope:

- a way the password, a token, a ticket or the MFA challenge reaches a log, an error text, a
  `Debug` output or a file that is readable by others;
- a way to make the client send a credential to a host other than Garmin's;
- header, path or query injection through a value the caller passes;
- a token file that is written with unsafe permissions or can be half written;
- a dependency with a known vulnerability that this crate does not handle.

Not in scope: Garmin's own services, an account that was already compromised, and a user who
shares their `oauth1_token.json` / `oauth2_token.json`. Those two files are as good as a
password; keep them private.

## Supported versions

The latest 1.x release gets fixes. Before 1.0.0 only the latest 0.x release did.

## What the project does about it

- `#![forbid(unsafe_code)]`; no `unsafe` anywhere.
- `Debug` of a token, a consumer key, a sign-in ticket and the credentials never prints a value.
- Token files are written with mode `0600` to a new file that is renamed into place.
- The request URL is left out of every transport error (a sign-in ticket can be in it).
- `cargo deny` checks advisories, licences and sources in CI, on every change and weekly. One
  known exception (the `chrono` unmaintained notice) is listed with its reason in `deny.toml`.
- Actions are pinned by commit and the workflow has read-only permissions.
