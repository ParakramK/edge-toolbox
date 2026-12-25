# Security — Milestone 0 design commitments

## Non-negotiables (enforced from M1, reviewed M7)

- **Envelope errors leak nothing**: `{success:false,error:{code,message}}`, correct status,
  no stack traces, no internal detail. Panics = 500 generic (default `panic=abort` condemns
  the isolate; acceptable, no partial state).
- **Sensitive headers never returned/logged**: Authorization, Cookie, Set-Cookie,
  Proxy-Authorization, any `*-api-key*`/token-like header. Redact by default-deny list +
  pattern match; tested with hostile fixtures in integration tests.
- **Never log**: credentials, cookies, secrets, generated passwords, request bodies
  (echo/json payloads). Logs: request-id, route, status, duration only.
- **CORS**: allowlist from Worker var (no `*` with credentials); OPTIONS handled centrally;
  public read-only GETs may be permissive *only* if no credentials are involved.
- **Body limits**: hard byte cap (e.g. 64 KiB default, per-endpoint override) enforced on
  `Content-Length` *and* actual bytes read; oversize → 413.
- **Randomness**: UUID/password = CSPRNG only (Workers crypto via getrandom-js / js_sys).
  Never `rand` thread_rng unaudited on wasm, never Math.random equivalents.
- **SSRF**: no arbitrary-URL fetch endpoint exists. M5 providers = fixed allowlisted hosts.
  QR/weather/etc. never fetch user-supplied URLs. If a future fetch-user-URL feature is
  proposed: block loopback/private/link-local/reserved, re-validate after redirects/DNS,
  timeouts — and it needs fresh approval. Note Workers `fetch` cannot target bare IPs anyway.
- **Redirects (M6)**: stored targets validated as http(s) URLs at write time; redirect
  responses use 302/307 to the stored URL only; paste content served as `text/plain`
  with `X-Content-Type-Options: nosniff` + CSP `default-src 'none'` — no HTML execution.
- **Rate limiting**: Cloudflare Rate Limiting binding `ABUSE_LIMITER` on `shorten`, `paste`,
  `qr`, `password`, `random` (30 requests / 60s production; 100 / 60s local so the full
  integration suite shares one counter). Key = `CF-Connecting-IP` (**never** `X-Forwarded-For`);
  exceeded requests get `429 RATE_LIMITED`. Limits are approximate and per Cloudflare location,
  and a shared NAT IP affects all users behind it.
- **Secrets**: only via `wrangler secret put` / dashboard; `.dev.vars` gitignored; CI uses
  env secrets. Nothing sensitive in wrangler config or source. `cargo audit` + `pnpm audit` in CI.
- **Cache policy**: `no-store` on echo/json/base64/password/random/uuid/storage responses;
  short public cache only where data is non-sensitive and stable (http-status catalogue).
- **Geo honesty**: IP geo is approximate — labelled as such in docs/responses; omitted when
  Cloudflare doesn't provide it (locally, `cf` props are mostly absent → fields omitted,
  integration tests assert structure, not fake geo values).
- **Local safety**: local dev never uses remote bindings by default (`wrangler dev --local`);
  no production resources touched by tests.
