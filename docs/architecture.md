# Architecture

A request goes from a method on `GarminConnect` to Garmin and back through four layers. The first
three are small; the fourth is most of the code.

```text
GarminConnect method           client.rs, ext_*.rs, extensions.rs, typed_methods.rs
      │  builds the path, query and body; wraps errors as "Error in <method>: …"
      ▼
HttpClient                     http.rs      the Bearer token, one refresh on 401,
      │                                      the 429 retry, the error text of the original
      ▼
Auth                           auth.rs      consumer key, OAuth1 → OAuth2 exchange
      │                        sso.rs       the sign-in page, ticket, MFA
      │                        oauth1.rs    the OAuth1 signature
      ▼
reqwest (rustls)               the wire
```

## Modules

| File | What it holds |
|---|---|
| `client.rs` | `GarminConnect`, its `Builder`, `Credentials`, the 33 members of the JavaScript class, token export and load, file download. |
| `ext_*.rs`, `extensions.rs` | The extensions: reads (`ext_account`, `ext_activities`, `ext_wellness`, `extensions`) and writes (`ext_write*`). One file per area. |
| `typed_methods.rs` | The `*_typed` forms: read the same `Value` as a struct, naming the type and the path on a mismatch. |
| `types/` | The typed response structs. `generated.rs` comes from the original's TypeScript declarations (`tools/gen_types.mjs`), `metrics.rs` from the shapes a read-only probe recorded (`tools/gen_shapes.mjs`). Do not edit them by hand. |
| `http.rs` | `HttpClient`: tokens behind a lock, refresh on 401 (one at a time, with a deadline), the retry on 429/427, multipart bodies, axios's query encoding. |
| `auth.rs`, `sso.rs`, `oauth1.rs` | Login. Hidden from the docs: not part of the stable API. |
| `token.rs` | `OAuth1Token`, `OAuth2Token`, `Tokens`, the token files (compatible with the JavaScript library's). |
| `clock.rs` | `Clock`: nonces, timestamps, the time and the local offset, behind a trait so tests can pin them. |
| `urls.rs` | Every Garmin URL, built from a domain or from explicit bases (for a fake server). |
| `error.rs` | `Error`, `TransportError`. The texts of errors the original also raises are kept. |
| `ext_args.rs` | The checks the extensions share (ids, uuids, pages, names). |

## Choices that explain the code

- **Methods return `serde_json::Value`.** Garmin's answers are undocumented and change. A `Value`
  never fails to load and loses nothing; the `*_typed` forms are there for who wants structs, and
  their fields are all optional.
- **The original's behaviour is kept** where the original has one, down to error texts and
  request bytes, and every such method is compared with captures of the real JavaScript library
  (`tests/golden/`, made by `tools/golden/`). Where this crate differs on purpose, the doc
  comment and the CHANGELOG say so.
- **Writes are read back.** Garmin answers 2xx to calls that do nothing, so a write is judged by
  reading the data again (`docs/real-account.md`). That is why a write's day and zone arguments
  match what the matching read uses.
- **No global state.** Tokens, the refresh and the retry belong to one client; two clients do not
  share a "refresh in progress" flag.
- **`unsafe` is forbidden.** TLS is `rustls`; the one C dependency is its crypto library.
- **A fake server, not the real one, in tests.** CI never contacts Garmin. The real-account
  harness (`examples/writes_check.rs`) is run by hand, with an environment variable that says so.
