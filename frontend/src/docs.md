# Documentation

Edge Toolbox is a Rust/WASM API on Cloudflare Workers plus browser-side tools. Everything runs without uploads or API keys.

## Start here

API routes live under `/api/v1` on the same origin. Browser tools call them directly with relative URLs.

```sh
curl https://your-domain/api/v1/health
```

Every API response is JSON using the same envelope:

```json
{"success": true, "data": {"status": "ok"}}
```

On failure: `{"success": false, "error": {"code": "...", "message": "..."}}`. No stack traces.

## Errors

| HTTP | Code | Meaning |
| --- | --- | --- |
| 400 | `INVALID_PARAMETER` | Bad query parameter, URL, codec input, or JSON |
| 404 | `NOT_FOUND` | Unknown route, or missing/expired link or paste |
| 405 | `METHOD_NOT_ALLOWED` | Unsupported method for that path |
| 413 | `PAYLOAD_TOO_LARGE` | Body exceeds 64 KiB |
| 429 | `RATE_LIMITED` | 30 requests / 60s per edge IP on abuse-prone routes |
| 502 | `UPSTREAM_ERROR` | DoH provider failed or timed out |
| 503 | `STORAGE_UNAVAILABLE` | KV binding not configured |

## Limits

- Request bodies: 64 KiB max, UTF-8.
- Short links and pastes: random 16-char IDs, `expires_in` 60-2592000s.
- Storage abuse protection: per-edge-IP rate limiting (approximate, per Cloudflare location).
- Compression tools run in the browser; files are never uploaded.
- Developer tools at `/tools` (JSON, YAML/TOML, encoding, hashing, JWT decode, ULID/OTP, binary inspector, file fingerprint, log analyzer, CSV processor, equation solver) run locally or via `/api/v1/*`; equation solving, log analysis, and CSV processing are Rust-backed (`POST /api/v1/equation-solve`, `/api/v1/log-analyze`, `/api/v1/csv-process`), and `POST /api/v1/fingerprint?algorithm=sha256|sha512` fingerprints bodies up to 64 KiB. The binary inspector stays browser-side. JWT decoding does not verify signatures. MD5 is checksum-only and not secure.

## Reference and self-hosting

- OpenAPI 3.1: `/openapi.json` (interactive: `/swagger`)
- Source, setup, deployment, and security: `README.md` and `docs/` in the repository.
