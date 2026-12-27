# Edge Toolbox

Small tools. Powerful APIs. A collection of lightweight developer utilities
running at the edge (Rust on Cloudflare Workers).

Built in public: CI and deploys run visibly on GitHub Actions
(`.github/workflows/`). Every push to `main` is tested, then deployed.

## Status

Implemented: request/IP intelligence, time, developer, DNS, storage (KV shortener
and pastes), plus browser-side image and PDF compressors.
Roadmap: `docs/ROADMAP.md`.

## Local development

Prerequisites: Rust (`wasm32-unknown-unknown` target), Node 22+, pnpm,
and OpenSSL dev headers (`libssl-dev` on Debian/Ubuntu) for `worker-build`.

```sh
pnpm install
pnpm build
pnpm test:unit
pnpm test:integration   # builds the Worker, starts wrangler dev, real HTTP tests
```

## Deployment

Deploys happen through GitHub Actions (`.github/workflows/deploy.yml`)
after CI passes. Required repository secrets: `CLOUDFLARE_API_TOKEN`,
`CLOUDFLARE_ACCOUNT_ID`, `KV_NAMESPACE_ID`; `ALLOWED_ORIGINS` is optional
(only for cross-origin browser calls).

## Docs

- `docs/ARCHITECTURE.md` - design and verified platform facts
- `docs/SECURITY.md` - security commitments
- `docs/TECHNICAL-DECISIONS.md`

## License

AGPL-3.0-only (`LICENSE`). Includes Ghostscript/Artifex `ghostpdl-wasm`
(AGPL-3.0, loaded on demand for strong PDF compression) and qpdf via
`qpdf-run` (Apache-2.0).
