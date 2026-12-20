# Coming from the JavaScript library

This crate is a port of [`garmin-connect`](https://github.com/Pythe1337N/garmin-connect) 1.6.2 (MIT). Every member of its `GarminConnect` class has a Rust counterpart (33 of 33; a test reads the list from the pinned library and fails if one is missing). The table in the [README](../README.md#from-javascript-to-rust) maps the names.

## Differences on purpose

- No process-wide "refresh in progress" flag: a failed token refresh returns an
  error instead of leaving later requests waiting forever.
- A failed refresh keeps the old token; only one refresh runs per client, and
  requests waiting on it get its new token or its error.
- Every request has a timeout, and each refresh has a deadline.
- Token files are written with mode `0600`.
- A 401 when no token is loaded is an error, not `undefined`.
- `Accept-Encoding` leaves out the obsolete `compress`.
- An upload that gets a 401 is sent again with the same file after the refresh. The
  JavaScript library re-sends an already-read file stream and never gets an answer.
- An MFA page is told apart (`Error::MfaRequired`, or a challenge from `start_login`); the
  original ends it in "Ticket not found or MFA". The `mfa_token` Garmin sends is passed on to the
  token exchange (garth does the same); a token without one exchanges as in the original.
- A 429 or 427 is retried and then `Error::RateLimited` (see "Rate limits and blocking"); the
  original reports the plain HTTP error.
- `update_weight` requires the time zone; the JavaScript library, given none, uses the
  process's zone.
- `update_weight`'s `dateTimestamp` is the wall clock of the given zone whatever zone the
  process runs in. The JavaScript library reads the UTC wall clock as a local time of the
  process and back, so in a process that is not in UTC its stamp is shifted (the instant
  2026-12-11T20:00Z for `Asia/Tokyo` came out as `2026-12-11T11:00:00.000` in a Tokyo process,
  not `2026-12-12T05:00:00.000`, and Garmin filed the weigh-in on the wrong day). In a UTC
  process the two agree.
- `update_hydration_log_ounces` sends `timestampLocal` in the same zone as `calendarDate`; the
  original sends the UTC time with the local day, and Garmin files the entry by the time, so
  east of UTC an early-morning entry landed on the day before.

## Same on disk

`export_token_to_file` and `load_token_by_file` read and write the same `oauth1_token.json` and `oauth2_token.json` files the JavaScript library does, so a session started by one keeps working in the other.
