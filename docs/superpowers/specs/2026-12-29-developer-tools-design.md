# Developer tools (hybrid) design

Origin: user request for JSON, YAML/TOML, Encoding, Hashing, Generators, Web categories; approach C (hybrid) selected over Rust-only (A) and browser-only (B).

## Intent
Add browser developer tools that run locally (privacy, no 64 KiB API body limit, no Worker cost per conversion) while the Rust API keeps generators and web lookups that benefit from an edge service.

## Split
- Browser (`frontend/src/pages/tools.astro`, one page, `?tool=` selector): JSON format/minify/validate/diff/to-CSV, JSON<->YAML, JSON<->TOML, Base64 encode/decode, URL encode/decode, HTML entities encode/decode, SHA-256/SHA-512 (Web Crypto), MD5 (pure JS, labelled checksum-only/not secure), JWT decode (no signature verification), ULID generation, TOTP generation from a supplied/generated secret.
- Rust API (existing + new): UUID, password, random, user-agent, http-status already exist. New: `GET /api/v1/ulid`, `GET /api/v1/otp` (generates a base32 secret when omitted, returns current 6-digit TOTP; optional `?secret=` computes a code for a supplied secret).

## Constraints
- No new Rust dependencies: ULID and SHA-1/HMAC for TOTP are implemented in `backend/src/developer.rs` using existing `getrandom`.
- New frontend deps only for parsers that cannot be hand-written safely: `yaml`, `smol-toml` (already present in the lockfile transitively).
- One Astro page for all browser tools to limit Astro/JS growth; homepage links point at `?tool=` variants.
- JWT tool must state it does not verify signatures. MD5 must state it is not secure.

## Approaches considered
- A Rust-only: rejected, sends sensitive input (secrets, JWTs, documents) to the Worker and hits body/rate limits.
- B browser-only: rejected, loses programmatic generator/OTP APIs entirely.
- C hybrid: chosen, each tool runs where it fits best.
