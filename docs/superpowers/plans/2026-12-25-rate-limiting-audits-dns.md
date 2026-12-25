# Rate limiting, dependency audits, DNS via DoH Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add native Cloudflare rate limiting on abuse-prone endpoints, dependency audits in CI, and a deterministic DNS-over-HTTPS endpoint.

**Architecture:** Cloudflare `[[ratelimits]]` binding checked in the Rust fetch entrypoint; CI audit steps; a DNS service module calling a fixed DoH JSON endpoint with a test-overridable `DNS_ENDPOINT` var.

**Tech Stack:** Rust (`worker` 0.9), Wrangler 4.177, GitHub Actions, Vitest.

**Spec:** `docs/superpowers/specs/2026-12-25-rate-limiting-audits-dns-design.md`

## Global Constraints
- `worker = 0.9.0`, `worker-build@0.9.0`, `wasm32-unknown-unknown`, no Tokio/threads.
- All `/api/v1/*` errors return `{success:false,error:{code,message}}` with correct HTTP status and `Cache-Control: no-store`.
- Never trust `X-Forwarded-For`; key on `CF-Connecting-IP`.
- Ordinary integration tests must not call live third-party APIs.
- Semantic commit messages; ask before committing/pushing.

## Review Focus
- Spoofed `X-Forwarded-For` header must not bypass the limit (integration test sends it).
- Rate-limited response must still carry CORS headers and standard error envelope (integration test with allowlisted Origin).
- `DNS_ENDPOINT` override must not allow arbitrary user-controlled URLs or SSRF (unit test validates name/type; endpoint comes only from Worker var).
- Missing/invalid DNS name or type must return `400` before any outbound request (integration test).
- Upstream DoH failure/timeout must return `502 UPSTREAM_ERROR` without internal details (integration test against fixture 500).

---

### Task 1: Rate limiting on abuse-prone endpoints

**Files:**
- Modify: `backend/wrangler.toml`, `backend/src/lib.rs`, `docs/SECURITY.md`, `docs/TECHNICAL-DECISIONS.md`, `frontend/src/pages/docs.astro`
- Test: `tests/integration/api.test.mjs`

**Interfaces:**
- Consumes: `env.rate_limiter("ABUSE_LIMITER") -> Result<RateLimiter>`, `RateLimiter::limit(key: String) -> Result<RateLimitOutcome>` where `RateLimitOutcome { success: bool }`.
- Produces: `429 RATE_LIMITED` envelope for limited routes.

- [ ] **Step 1: Add binding** in `backend/wrangler.toml` top-level and `[env.local]`:
  `[[ratelimits]] name = "ABUSE_LIMITER"`, `namespace_id = "1001"`, `[ratelimits.simple] limit = 30`, `period = 60`.
- [ ] **Step 2: Write failing integration test** in `tests/integration/api.test.mjs`: send 31 `GET /api/v1/password` requests (each unique to avoid other counters), assert first 30 are 200 and 31st is `429` with `error.code == "RATE_LIMITED"`, `Cache-Control: no-store`, and `Access-Control-Allow-Origin` when `Origin: http://localhost:4321` is sent; send 31st with spoofed `X-Forwarded-For` and assert still 429.
- [ ] **Step 3: Run `timeout 150 pnpm test:integration` and confirm the new test fails.**
- [ ] **Step 4: Implement check** in `backend/src/lib.rs` after `OPTIONS` and `/view-paste/*` handling, before route logic: for paths in `["/api/v1/shorten", "/api/v1/paste", "/api/v1/qr", "/api/v1/password", "/api/v1/random"]`, call `env.rate_limiter("ABUSE_LIMITER")` and `limit(req.headers().get("CF-Connecting-IP").ok().flatten().unwrap_or_else(|| "unknown".into()))`; on `!outcome.success` return `json_response` for `ApiError::RateLimited` (429, `RATE_LIMITED`). If binding lookup fails (e.g. offline harness), skip the check. Never read `X-Forwarded-For`.
- [ ] **Step 5: Run `timeout 150 pnpm test:integration`; confirm all tests pass.**
- [ ] **Step 6: Document** approximate per-location limits and shared NAT caveat in `docs/SECURITY.md`, `docs/TECHNICAL-DECISIONS.md`, and `frontend/src/pages/docs.astro` (error table: `429 RATE_LIMITED`).
- [ ] **Step 7: Verify** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `pnpm lint`, `pnpm build`, `pnpm test`.

### Task 2: Dependency audits in CI

**Files:**
- Modify: `.github/workflows/ci.yml`

- [ ] **Step 1: Add steps** after `cargo build`: `cargo install -q cargo-audit && cargo audit --file backend/Cargo.lock --ignore-unfixable`, and `pnpm audit --audit-level high`.
- [ ] **Step 2: Verify** YAML parses and run both audit commands locally; report any advisories found (do not hide failures).

### Task 3: DNS via DoH

**Files:**
- Create: `backend/src/dns.rs`
- Modify: `backend/Cargo.toml`, `backend/src/lib.rs`, `backend/wrangler.toml`, `docs/openapi.json`, `frontend/src/pages/docs.astro`, `scripts/test-integration.mjs`, `tests/integration/api.test.mjs`, `tests/fixtures/doh.mjs`

**Interfaces:**
- `dns::validate_query(name: &str, kind: &str) -> Result<(String, String), ApiError>`: hostname max 253 chars, labels `[A-Za-z0-9-]`, no leading/trailing hyphen, no scheme/IP/credentials; `kind` in `A, AAAA, TXT, MX, NS, CNAME`.
- `dns::lookup(name: &str, kind: &str, endpoint: &str) -> Result<worker::Response, ApiError>`: GET `<endpoint>?name=<name>&type=<kind>` with `Accept: application/dns-json`, 5s timeout, JSON pass-through of `Status`/`Question`/`Answer` only, `Cache-Control: public, max-age=60`.
- Consumes: Worker var `DNS_ENDPOINT` (default `https://cloudflare-dns.com/dns-query`); local integration sets `DNS_ENDPOINT` to fixture server.

- [ ] **Step 1: Add unit tests** in `backend/src/dns.rs` for `validate_query` (valid domain, empty, IP, URL, label >63 chars, unsupported type).
- [ ] **Step 2: Run `cargo test --manifest-path backend/Cargo.toml` and confirm they fail.**
- [ ] **Step 3: Implement `backend/src/dns.rs`** using `js_sys::Date::now`, `worker::Fetch` or `Fetch::new()` with 5000ms timeout (verify `worker::Fetch` API in `worker-0.9.0/src/fetch.rs` before coding), and `serde_json` filtering of response fields. Map network/non-200/non-JSON to `ApiError::UpstreamError` (`502 UPSTREAM_ERROR`), never exposing upstream body.
- [ ] **Step 4: Wire route** `GET /api/v1/dns` in `backend/src/lib.rs` using `env.var("DNS_ENDPOINT")` default; return `dns::lookup` response with CORS headers; add `/api/v1/dns` to `GET_ROUTES`; set `DNS_ENDPOINT` in `[env.local.vars]` and test fixture override in `scripts/test-integration.mjs`.
- [ ] **Step 5: Create local fixture** `tests/fixtures/doh.mjs` HTTP server answering `/dns-query` for `example.com` (200 JSON), `fail.example` (500), and hanging for `slow.example`; start it from `scripts/test-integration.mjs` and set `API_DNS_ENDPOINT` env for wrangler dev.
- [ ] **Step 6: Add integration tests**: valid `A` lookup returns `Status: 0` and `Answer`; invalid name/type -> 400; fixture 500 -> 502 `UPSTREAM_ERROR`; slow fixture -> 502 within 6s; POST -> 405.
- [ ] **Step 7: Update `docs/openapi.json`** and generated docs (`/docs`) with `/api/v1/dns` parameters and examples; document DoH/timeout/limitations in `docs/TECHNICAL-DECISIONS.md`.
- [ ] **Step 8: Verify** full `pnpm test`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `pnpm lint`, `pnpm build`, `wrangler deploy --dry-run`.
