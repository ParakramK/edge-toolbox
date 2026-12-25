# Technical decisions — M0 (each revisable with evidence)

1. **workers-rs `worker` crate + `worker-build`** — official Rust path. Built-in `Router`,
   no axum/hyper (skip `http` feature). Revisit only if routing outgrows it.
2. **One Worker serves API + frontend** via Workers Static Assets,
   `run_worker_first=["/api/*"]`, `binding="ASSETS"`. Astro outputs static files only
   (no SSR adapter → no JS Worker entrypoint competing with the Rust one).
3. **Integration tests = spawn `wrangler dev --local`, real HTTP via Vitest/Node fetch**
   (spec §8B literal). Rejected `@cloudflare/vitest-pool-workers` as primary: no real socket,
   awkward module-manifest for Rust WASM. Startup failure = test failure, never skip.
4. **Time**: epoch ← `js_sys::Date::now()`; `chrono` for format/parse. `chrono-tz` measured
   in M2: wasm 198K -> 1.5M raw / 348K gzipped (free-tier compressed limit 3MB) - kept;
   Intl FFI rejected as not worth the fragility. Note: `worker`'s `timezone` feature also enabled.
5. **UUID/random**: try `uuid`+`getrandom` js backend in M1 behind a compile+runtime proof;
   fallback `crypto.randomUUID()`/`getRandomValues` via js_sys. Passwords from CSPRNG bytes.
6. **QR**: `qrcode` crate → SVG output. No PNG/image stack.
7. **Validation**: hand-rolled per-endpoint (small surface); `validator` crate skipped unless
   duplication proves worse.
8. **DNS**: DNS-over-HTTPS JSON (`https://cloudflare-dns.com/dns-query`, overridable via
   `DNS_ENDPOINT` var for local fixture tests) — Workers has no UDP, so classic DNS/ping are
   impossible; DoH is the honest implementation. 5s timeout via `AbortSignal`, response filtered
   to `Status`/`Question`/`Answer`, `Cache-Control: public, max-age=60`, failures mapped to
   `502 UPSTREAM_ERROR`.
9. **Storage (M6)**: KV only (no D1/R2/DO unless a concrete need appears). IDs from CSPRNG.
10. **Rate limiting**: native `[[ratelimits]]` binding (30/60s prod, 100/60s local) keyed on
    `CF-Connecting-IP`; no KV counter or Durable Object. Local Wrangler persists counters in
    `.wrangler/state/v3/ratelimit`, which test harnesses clear at startup for determinism.
11. **Config format**: `wrangler.toml`;
    build command inline. Compatibility date pinned at M1 creation.
11. **No git yet**: init in M1 only with approval; commits/pushes always require explicit
    per-milestone approval (spec §14).

## Known limitations (stated, not hidden)
- Local `wrangler dev`: `cf` geolocation/ASN fields largely absent → endpoints omit them.
- Workers CPU/subrequest/size limits bound QR input, DoH fan-out, and bundle (chrono-tz!).
- Rate limiting per-IP is edge best-effort; storage abuse controls also need size/expiry caps.
