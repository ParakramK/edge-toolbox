# Edge Toolbox

Small tools. Powerful APIs. A collection of lightweight developer utilities
running at the edge (Rust on Cloudflare Workers).

Built in public: CI and deploys run visibly on GitHub Actions
(`.github/workflows/`). Every push to `main` is tested, then deployed.

## Status

Implemented: request/IP intelligence and time utilities (M2).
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
on push to `main`. Required repository secrets: `CLOUDFLARE_API_TOKEN`,
`CLOUDFLARE_ACCOUNT_ID`. Set `ALLOWED_ORIGINS` in `backend/wrangler.toml`
to the production origin before the first deploy.

## Docs

- `docs/ARCHITECTURE.md` - design and verified platform facts
- `docs/SECURITY.md` - security commitments
- `docs/TECHNICAL-DECISIONS.md`
