# Developer Tools (Hybrid) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Add JSON/YAML/TOML/encoding/hashing/JWT browser tools and Rust ULID/OTP generator endpoints.

**Architecture:** Browser page `frontend/src/pages/tools.astro` does deterministic transforms locally (Web Crypto, `yaml`, `smol-toml`); Rust `backend/src/developer.rs` gains ULID + TOTP/HOTP, wired in `backend/src/lib.rs`.

**Tech Stack:** Astro, TypeScript, Rust/worker, yaml, smol-toml

**Spec:** docs/superpowers/specs/2026-12-29-developer-tools-design.md

## Global Constraints
- No new Rust dependencies.
- JWT decode-only; MD5 labelled not secure.

## Review Focus
- Invalid JSON/YAML/TOML input shows an error, never a crash or partial success.
- JWT with wrong segment count or bad base64url shows an error.
- TOTP secret handling: generated secrets are random; supplied secret must be valid base32.
- MD5 output for "abc" must be 900150983cd24fb0d6963f7d28e17f72.
- Unicode input must round-trip through Base64.

---

### Task 1: Rust ULID + OTP

**Files:**
- Modify: `backend/src/developer.rs`, `backend/src/lib.rs`
- Test: `backend/src/developer.rs` unit tests

**Interfaces:**
- Produces: `pub fn ulid() -> String`, `pub fn otp_data(secret: Option<&str>) -> Result<Value, ApiError>`, routes `GET /api/v1/ulid`, `GET /api/v1/otp?secret=`

- [ ] Write failing unit tests (ULID shape/monotonic prefix length 26; OTP with RFC 4226 secret "12345678901234567890" base32 GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ at counter viainternal fn gives 94287082->6-digit "287082"... use known HOTP vector count 0 -> 755224)
- [ ] Run `cargo test --manifest-path backend/Cargo.toml` and confirm failure
- [ ] Implement ULID, base32, SHA-1, HMAC, HOTP/TOTP, wire routes + GET_ROUTES
- [ ] Run cargo test, confirm pass

### Task 2: Browser tools page

**Files:**
- Create: `frontend/src/pages/tools.astro`
- Modify: `frontend/src/pages/index.astro`, `frontend/src/layouts/Base.astro` (Tools nav link)
- Test: `tests/e2e/app.spec.mjs` (tools page: JSON format, SHA-256 known vector, JWT decode error)

**Interfaces:**
- Consumes: `?tool=` query values: json-format, json-minify, json-validate, json-diff, json-to-csv, json-to-yaml, yaml-to-json, json-to-toml, toml-to-json, base64-encode, base64-decode, url-encode, url-decode, html-encode, html-decode, sha256, sha512, md5, jwt-decode, ulid, otp, user-agent, http-status

- [ ] Implement page with tool select, input/output textareas, run on input/button; generators call Rust APIs where they already exist and ULID/OTP locally for instant results, falling back to API copy semantics
- [ ] Add homepage tool cards + nav link
- [ ] Add e2e tests
- [ ] Run `pnpm lint && pnpm build && pnpm test:e2e`

### Task 3: OpenAPI + docs

**Files:**
- Modify: `docs/openapi.json`, `frontend/src/docs.md`

- [ ] Add `/api/v1/ulid` and `/api/v1/otp` paths; mention tools page
- [ ] Re-run lint/build/e2e
