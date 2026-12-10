# garmin-connect-rs

> **Unofficial.** Not affiliated with, endorsed by, or supported by Garmin Ltd.
> "Garmin" and "Garmin Connect" are trademarks of Garmin Ltd. This crate talks to
> undocumented endpoints that Garmin can change at any time.

A Rust client for Garmin Connect, ported from the JavaScript library
[`garmin-connect`](https://github.com/Pythe1337N/garmin-connect) **v1.6.2** (MIT).

## Status

Work in progress — nothing is released yet. Progress is tracked in this repo's
issues; the first release (`v0.1.0`) covers:

- SSO login with username + password (no MFA, same as the original)
- OAuth1 → OAuth2 token exchange and refresh
- token export/import, including the same `oauth1_token.json` / `oauth2_token.json`
  files the JavaScript library writes, so existing sessions keep working
- `get_user_profile` and authenticated `get` / `post` / `put` / `delete`

## Differences from the JavaScript library (on purpose)

- No process-wide "refresh in progress" flag: a failed token refresh returns an
  error instead of leaving later requests waiting forever.
- Every request has a timeout.

## How it is built

Test-first. Every behaviour is pinned by a test against a fake Garmin server
before the code is written; no test calls the real Garmin.

## License

MIT — see [LICENSE](LICENSE). Includes the original library's copyright notice.
