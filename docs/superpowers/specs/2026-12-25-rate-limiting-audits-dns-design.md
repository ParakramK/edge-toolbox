# Design: rate limiting, dependency audits, DNS via DoH

## Intent
Close explicit spec requirements (§6 rate limiting, §10/§12 dependency auditing, §5E DNS) without external API keys or new infrastructure.

## Goals
- Protect abuse-prone endpoints from a single client with Cloudflare's native Rate Limiting binding.
- Surface vulnerable Rust/JS dependencies in CI.
- Add an honest DNS lookup endpoint using DNS-over-HTTPS (Workers has no UDP).

## Non-goals
- No strict global quota across all Cloudflare locations (would need Durable Objects).
- No user accounts or API keys.
- No arbitrary URL fetching or ping proxy.

## Approaches
- **Rate limiting:** Cloudflare Rate Limiting binding (chosen) vs KV counter (extra KV I/O, racy) vs external WAF rules (not reproducible).
- **Audits:** `cargo audit` + `pnpm audit` in CI (chosen); no new tools installed locally.
- **DNS:** Cloudflare 1.1.1.1 DoH JSON API (chosen) vs `node:dns` compatibility shim (also DoH, less control over timeouts/errors).

## Design
1. `backend/wrangler.toml`: `[[ratelimits]] name = "ABUSE_LIMITER"`, `namespace_id = "1001"`, `simple = { limit = 30, period = 60 }` in top-level and `[env.local]`.
2. `backend/src/lib.rs`: one check before handling `POST /api/v1/shorten`, `POST /api/v1/paste`, `GET /api/v1/qr`, `GET /api/v1/password`, `GET /api/v1/random`. Key = `CF-Connecting-IP` (edge-set, fallback `"unknown"`), never `X-Forwarded-For`. On `{success:false}` return `429 RATE_LIMITED` in standard JSON envelope with `Cache-Control: no-store` and CORS headers. If binding missing in local dev, fail open (do not break offline tests); production binding is part of config.
3. `docs/SECURITY.md` and `docs/TECHNICAL-DECISIONS.md`: document approximate, per-location limits, spoof-proof key source, and that `CF-Connecting-IP` can represent shared NAT users.
4. `.github/workflows/ci.yml`: add `cargo install cargo-audit && cargo audit --manifest-path backend/Cargo.lock` (or `cargo audit --file backend/Cargo.lock`) and `pnpm audit --audit-level high`. Keep non-blocking initially? No: gate CI on advisories with no fix available (`--ignore-unfixable` for cargo) so existing transitive advisories do not deadlock deploys.
5. `GET /api/v1/dns?name=<domain>&type=<A|AAAA|TXT|MX|NS|CNAME>`: validate hostname (no URLs/IPs/credentials, max 253 chars) and type allowlist; single `fetch` to fixed `https://cloudflare-dns.com/dns-query` with `Accept: application/dns-json`, 5s timeout via `AbortController` (js_sys), pass through `Status`, `Answer`, `Question` only; `no-store` or short `max-age=60`; map provider/network failures to `502 UPSTREAM_ERROR` without leaking internals. Add to OpenAPI, docs, and integration tests with a local fixture/mock provider so ordinary CI stays deterministic (provider URL configurable via Worker var `DNS_ENDPOINT`, default Cloudflare DoH, override to local test server in integration harness).

## Constraints
- `worker` 0.9 `RateLimiter::limit` takes only a `key` (no `delta`); separate bindings if different limits are needed later.
- Rate limits are approximate per location; no strict global quota.
- Integration tests must not depend on live third-party DNS; local fixture server required for DNS tests.

## What's left
Implementation order: rate limiting + audits first, verify, then DNS via DoH with deterministic tests.
