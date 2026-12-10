# Golden captures

`capture.mjs` runs the JavaScript library `garmin-connect` **1.6.2** (same axios,
form-data, oauth-1.0a, qs and luxon versions vert resolves: see `package.json`
`overrides`) against a local fake server and writes what it sends to
`tests/golden/`. The Rust port is tested against these files.

- **Never contacts Garmin or S3.** An axios adapter rewrites every URL to
  `http://127.0.0.1:<port>/<original-host>/<path>` and hands it to axios's real
  Node http adapter, so headers and body bytes are what the library would send.
  It also works with networking off: `unshare -rn sh -c 'ip link set lo up; node capture.mjs'`.
- **No real credentials.** Username `test-user@example.com`, password `test-pass word&+`;
  all tokens are made up (`OT1`, `AT1`, …).
- **Deterministic.** `Date`, `Date.now`, `Math.random` and `crypto.randomBytes` are
  frozen, so two runs give byte-identical files. Frozen time: 2025-12-10T00:00:00Z, TZ UTC.
- `Host` is recorded as the original host; `Content-Length` is as sent.

Re-run: `npm ci && node capture.mjs` from this folder (Node 22).

## Files
- `<scenario>.json`: `requests` (method, url, query, headers in wire order, body as UTF-8 and base64) plus the call's `result` or `error` text.
- `export_token_files/`: the two files `exportTokenToFile` writes after `login_ok`.
- `oauth1_vectors.json`: signing inputs and the exact `authorize()`, header and `qs.stringify` output of `oauth-1.0a` 2.2.6.

## Facts these captures established (2026-12-10)
1. Login sends 6 requests: consumer GET (S3), SSO embed GET, sign-in GET, sign-in POST, preauthorized GET, exchange POST.
2. **No cookies are sent back** between login steps (axios on Node has no cookie jar); the fake server sets one in step 2 and no later request carries a `Cookie` header.
3. **The sign-in POST is `multipart/form-data`** with a form-data boundary, even though the code sets `Content-Type: application/x-www-form-urlencoded`: axios replaces it with form-data's own header.
4. The SSO GETs and the consumer GET send axios's default `User-Agent: axios/1.18.1` and `Accept: application/json, text/plain, */*`; only the sign-in POST uses the browser User-Agent.
5. The exchange POST carries the OAuth params in the query string, `Content-Length: 0`.
6. `var status = "LOCKED"` (with spaces) does **not** trigger the locked-account error; `var status="LOCKED"` does.
7. After one failed refresh, the next 401 waits forever (`get_401_refresh_fails`: second call gave no answer within 1.5 s). This is the bug the Rust port does not copy.
8. `expires_at` = now + `expires_in` in seconds; it is fractional when the clock is not on a whole second.
