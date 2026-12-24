# Architecture — Milestone 0 (research only, pending approval)

## Environment inspected (2026-12-25, this machine)

| Item | Found | Status |
|---|---|---|
| rustc / cargo | 1.101.0 | OK |
| `wasm32-unknown-unknown` target | **not installed** (only `x86_64-unknown-linux-gnu`) | `rustup target add wasm32-unknown-unknown` in M1 setup |
| Node / pnpm | v26.15.1 / 12.30.1 | OK |
| wrangler | not on PATH | expected via pnpm devDependency (`pnpm dlx wrangler` / package.json) |
| git repo | **none** (`not a git repository`) | init only when user approves (never auto-commit) |
| Repo contents | empty except `.agents/`, `skills-lock.json` | greenfield |

## Verified platform facts (official Cloudflare docs + workers-rs README, Dec 2026)

- Rust on Workers = `worker` crate (workers-rs) + `worker-build` custom build command in
  `wrangler.toml`/`wrangler.jsonc`: `command = "cargo install worker-build && worker-build --release"`.
  `wrangler dev` runs it, output is a JS shim + `.wasm` modules. Target is `wasm32-unknown-unknown`.
- No Tokio/async-std runtime, no threads, no fs, no native sockets. `async` works via
  `wasm-bindgen-futures`/`spawn_local`. Panics default to `panic=abort` (isolate condemned);
  `--panic-unwind` (nightly) is available later if needed — not recommended initially.
- Size: release profile `lto=true, codegen-units=1`; **do not set `strip=true`** (removes
  `target_features` section wasm-bindgen needs). `wasm-opt` via worker-build.
- Workers Static Assets: `[assets] directory="<astro dist>", binding="ASSETS",
  run_worker_first=["/api/*"]` → assets-first for pages (free, no Worker invocation),
  Worker-first only for `/api/*`. Worker falls through to `env.ASSETS.fetch()` otherwise.
  This is the single-Worker frontend+API topology. No separate Pages/hosting.
- Networking: outbound = `fetch()` subrequests only (plus TCP `connect()`, blocked to
  Cloudflare IPs). **No UDP, no ICMP → no raw DNS, no ping.** Fetch to bare IPs is blocked;
  URLs/hostnames only. Subrequest limits per request apply (plan-dependent).
- Local dev/testing: `wrangler dev` runs real `workerd` locally (Miniflare under the hood),
  KV/etc. simulated locally, **no remote bindings unless explicitly configured**.

## Proposed topology

```
pnpm workspace (root package.json)
├── backend/                 Rust Worker crate (worker = workers-rs)
│   ├── Cargo.toml           (lto, codegen-units=1; NO strip)
│   ├── wrangler.jsonc       build.command=worker-build; [assets] -> ../frontend/dist,
│   │                        run_worker_first=["/api/*"]; KV binding only from M6
│   └── src/
│       ├── lib.rs           #[event(fetch)] entry → router::run(req, env)
│       ├── router.rs        worker::Router (built-in, no axum — see decisions)
│       ├── error.rs         ApiError enum (thiserror) → {success:false,error:{code,message}}
│       ├── response.rs      ok()/err() helpers, cache headers, body-size guard
│       ├── middleware/      cors.rs (allowlist from var), request_id.rs; security = headers fn
│       ├── routes/          system, request, time, developer, generators, network, external(M5), storage(M6)
│       ├── services/        weather/country/currency/dns(M5) — provider trait only when 2nd impl exists
│       └── utils/           encoding (base64/url via crates), validation
└── frontend/                Astro (static output, no SSR adapter needed)
    └── dist/  ── served by Worker Static Assets; playground = minimal inline JS islands
tests/integration/           Vitest (Node env) — spawns wrangler dev, real HTTP (see TESTING plan in ROADMAP)
tests/e2e/                   Playwright against the same local wrangler dev server
docs/  scripts/  .github/workflows/
```

Single deployable: one Worker script + asset bundle. One `wrangler deploy`.

## Request flow

`fetch` event → request_id → CORS/OPTIONS → router match (`/api/v1/*`; else ASSETS) →
handler validates (size limits *before* body read where possible) → `{success,data|error}`
JSON, correct status, `Cache-Control` per endpoint class (no-store for generators/echo/
storage; short max-age only for http-status/country-type data).

## Dependency decisions (verify-compile in M1, drop if failing)

| Crate | Verdict |
|---|---|
| `worker` (workers-rs) | core; pin version from template at M1 |
| `serde`, `serde_json`, `thiserror`, `url` | pure Rust, safe |
| `uuid` v4 | needs `getrandom` `js` backend on wasm32-unknown-unknown — must verify compile+runtime in M1; fallback: read `crypto.randomUUID()` via `js_sys`, or hand-roll v4 from `worker`'s random bytes. Do not ship unverified. |
| `chrono` | **no clock feature**: `Utc::now()` panics on wasm32-unknown-unknown (no OS clock). Epoch ms from `js_sys::Date::now()`; chrono only for format/parse. |
| `chrono-tz` | IANA tz data is large (binary-size risk). Defer to M2: measure build size; alternative = validate name against a small embedded list + offset computation via `Intl` through js_sys. Decide with data, not guess. |
| `qrcode` | pure Rust OK; emit **SVG string**, not PNG (avoids image/png crates). Size/input caps required. |
| `base64`, `percent-encoding` (via `url`) | pure Rust, safe |
| `validator` | **skip initially** — hand-rolled checks are fewer deps and adequate; add only if validation grows repetitive |
| `axum`/`hyper` via worker `http` feature | **skip** — built-in `worker::Router` covers our route count; revisit only if routing/params outgrow it |

## Endpoint → milestone mapping (unchanged from spec)

M1: health, version · M2: whoami, ip, geo, headers, user-agent, time, timestamp, timezone ·
M3: uuid, random, password, echo, json, base64, url-encode, url-decode, http-status, qr ·
M4: frontend+explorer+e2e · M5: weather, country, currency, dns(DoH) · M6: shorten, paste (KV) ·
M7: security review · M8: OpenAPI final, CI, release docs.

## Testing architecture (the load-bearing decision)

Spec §8B mandates: build real WASM → start real local runtime → real HTTP → fail nonzero,
without manual `wrangler dev`. Two supported mechanisms exist:

1. **`wrangler dev` subprocess (recommended, literal spec compliance).**
   Integration script: build happens via wrangler's build command; spawn
   `wrangler dev --local --port 8787`, poll `/api/v1/health` until ready (fail loudly on
   timeout/startup error — never silently skip), run Vitest in Node env using global `fetch`
   against `http://localhost:8787`, terminate process tree in `finally`.
   Pros: real HTTP over a socket, asset routing included, exactly M1 `wrangler dev` path.
   Cons: worker-build on each startup (slow, cached by cargo).
2. `@cloudflare/vitest-pool-workers` / Miniflare `dispatchFetch` — runs tests *inside*
   workerd, no socket. Faster, but does not exercise the literal HTTP server and (for Rust)
   needs the Miniflare module-manifest dance from workers-rs README. Rejected as primary;
   may be added later for binding-level unit tests.

E2E (Playwright, M4) reuses option 1's server. External providers (M5) are fixture/mocked
at the service seam; no live third-party calls in ordinary CI.

## Risks / open questions for approval

1. `uuid`+`getrandom/js` and `chrono` clock behavior — compile-verified in M1, fallbacks noted.
2. `wrangler dev` startup time on first build (worker-build install) — acceptable; CI caches cargo.
3. Timezone strategy (chrono-tz size vs Intl) — decide in M2 with measured bundle size.
4. ~~No git repo yet~~ Done in M1 (`git init`, no commits made).
5. `worker-build 0.9` needs OpenSSL dev headers on the host (`libssl-dev` + `pkg-config`, i.e. `sudo apt-get install -y libssl-dev pkg-config` on Debian/Ubuntu). `worker 0.7` + `worker-build 0.7.4` was tried and rejected: its macros no longer compile on rustc 1.101.
