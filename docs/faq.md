# FAQ

## Is this official?
No. It is not affiliated with, endorsed by or supported by Garmin Ltd. It uses undocumented
endpoints that Garmin can change at any time.

## Does it work with multi-factor login?
There is a two-step login (`start_login`, `resume_login`) written from garth 0.4.46's sign-in. It
has only run against a fake server, because no account with MFA has tried it, so treat it as
experimental. The password login and the saved tokens are what has run on a real account.

## How do I avoid logging in every time?
Save the tokens (`export_token_to_file`) and load them next time (`load_token_by_file`). They are
the same two files the JavaScript library writes. A request can refresh the OAuth2 token, so save
again after you use the client. Treat the files like a password: anyone who has them is you.

## Why do the methods return `serde_json::Value`?
Garmin's answers are undocumented and change. A `Value` always loads and loses nothing. If you
want structs, use the `*_typed` form of a method; its fields are all optional because no one can
promise Garmin sends them. The typed structs are inferred from one account's answers, so a field
may turn out to have another type (see [stability](stability.md)).

## A method fails with an HTTP error that worked yesterday.
Garmin probably changed or removed the endpoint. Open an issue with the method, the status and the
crate version, and say what the Garmin Connect website does now. Nothing in the crate can promise
an endpoint stays.

## I get "Garmin is rate limiting this client".
Garmin answered 429 or 427 and the retries ran out (default 3, with backoff, or what
`Retry-After` says). Slow down, cache what you read, and avoid logging in in a loop: the sign-in
itself is rate limited and is never retried. `Builder::rate_limit_retries` and
`rate_limit_backoff` change the policy.

## Which day does a date argument mean?
A read's `Option<DateTime<Utc>>` is turned into a calendar day in the **process's** time zone, as
the JavaScript library does, and no date means now. The writes that file an entry under a day
(weigh-ins, blood pressure, naps) take the account's time zone as a string, because a server in
UTC and an account in Jakarta disagree about which day an evening is. See the guide.

## A write answered OK but nothing changed.
Garmin answers `2xx` to many calls that do nothing. Read the data back. The writes in this crate
were run that way on a real account ([real-account.md](real-account.md)); the 14 behind the
`unverified-writes` feature were not.

## Does it work with `garmin.cn`?
Every URL is the `garmin.com` one with the host swapped, and that is tested. No answer from
China's servers has been seen, so it is checked by construction, not by use.

## Which Rust version, and which async runtime?
Rust 1.88 or newer (the MSRV is checked in CI and raised only in a minor release). The client is
async and runs on Tokio.

## Why is `chrono` in the API, if it is unmaintained?
Its maintainer has wound it down. It still works, 1.x stays on it, and a change of date library is
a 2.0 matter ([stability](stability.md)).

## Can I use it from a server, or from many tasks?
Yes: `GarminConnect` is `Send + Sync`, its futures are `Send`, and one client serialises its token
refresh. Share one client between tasks (an `Arc`), not one per request.

## Where do I report a security problem?
Privately: [SECURITY.md](../SECURITY.md).
