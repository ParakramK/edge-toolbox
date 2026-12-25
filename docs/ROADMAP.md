# Roadmap (milestones per spec §13; nothing built yet)

## M0 — Research & architecture ✅ (this doc set, awaiting approval)
Env inspected; workers-rs/Static Assets/DNS/testing verified against official docs.
**Gate: user approval before any code.**

## M1 — Foundation
- `git init` (no commits without explicit approval), pnpm workspace, `backend/` via
  `cargo generate cloudflare/workers-rs` template *patterns* (hand-written to our layout,
  not generated blindly), `rustup target add wasm32-unknown-unknown`.
- Router skeleton, structured success/error envelope, CORS allowlist (var-driven),
  request-id, body-size guard, `GET /api/v1/health`, `GET /api/v1/version`.
- Verify: `uuid` v4 compiles+runs on target (fallback: js_sys randomUUID); `cargo test`.
- Integration harness (scripts/test-integration): spawn `wrangler dev --local`, poll health,
  Vitest HTTP tests (health/version/404/method/CORS/OPTIONS), teardown, nonzero on failure.
- Root scripts: `test:unit`, `test:integration` (frontend/e2e stubs added in M4).

## M2 — Request intelligence + time
whoami/ip/geo/headers(redaction)/user-agent, time/timestamp/timezone.
Timezone decision made with measured bundle size. Unit + HTTP integration per endpoint.

## M3 — Developer utilities
uuid, random, password (crypto-random, never logged), echo, json (malformed→400),
base64, url-encode/decode, http-status, qr (SVG, capped input). Body limits tested.

## M4 — Frontend
Astro static site (home, catalogue, docs pages from OpenAPI), playground (endpoint select,
params/body, fetch, copy curl/response), dark/light, a11y. Playwright e2e vs local Worker.

## M5 — External utilities
weather, country, currency (documented providers, secrets via wrangler secret, timeouts,
cache, fixture-based deterministic tests); dns via **DoH JSON API to 1.1.1.1** (no UDP in
Workers — see TECHNICAL-DECISIONS). No fake ping, no generic proxy.

## M6 — Storage (KV) — only after security design sign-off
shorten, paste, paste/:id. Unguessable ids, expiry, size caps, rate limiting, safe redirects,
plain-text rendering (no HTML execution). Local KV integration tests.

## M7 — Security & reliability review
SSRF/CORS/rate-limit review, `cargo audit`+pnpm audit, dependency pruning, bundle-size check,
full pipeline.

## M8 — Release
OpenAPI 3.x finalized to match implemented endpoints only, GitHub Actions CI (fmt, clippy,
unit, wasm build, integration, frontend build, e2e, audits), README/DEPLOYMENT/DEVELOPMENT
docs, LICENSE, release checklist.

## Internal notes (deferred)
- `RUSTSEC-2026-0555`: `chrono-tz` is unmaintained (INFO, no patched version; `cargo audit` allows it as a warning). Migrate time/timezone handling from `chrono` + `chrono-tz` to maintained `jiff` (`js` + `tzdb-bundle-platform` features on `wasm32-unknown-unknown`) in a later milestone; measure WASM bundle size against 348K gzip before committing to the swap. Recommended alternative per advisory: https://github.com/chronotope/chrono/issues/1768.

## Commands (from M1)
`pnpm test:unit` · `pnpm test:integration` (auto wrangler lifecycle) · `pnpm test:e2e` (M4) ·
`pnpm test` (only runs stages that exist; report prints only what ran).
Also: `cargo fmt --check`, `cargo clippy`, `cargo test`, `pnpm lint`, `pnpm build`.
