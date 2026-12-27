# Hybrid PDF Strong Compression Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add opt-in Ghostscript-powered strong PDF compression alongside the existing lossless qpdf path, with AGPL-3.0 licensing.

**Architecture:** Static Astro page invokes qpdf-run in a Web Worker for lossless optimization, or dynamically loads a second Web Worker containing `@okathira/ghostpdl-wasm` for strong compression with image downsampling. No uploads or backend changes.

**Tech Stack:** Astro 7, TypeScript, `qpdf-run`, `@okathira/ghostpdl-wasm` (AGPL-3.0), Playwright.

**Spec:** `docs/superpowers/specs/2026-12-27-pdf-strong-compression-design.md`

## Global Constraints
- Ghostscript WASM asset loaded lazily only on strong-compression click; never on page load.
- Friendly errors, no raw exception pointers; always offer original PDF download on failure or larger output.
- Preserve existing lossless behavior and all 16 existing e2e tests.
- Project license becomes AGPL-3.0-only with upstream attribution.
- Semantic commits; ask before committing/pushing.

## Review Focus
- 16 MB Ghostscript asset must not be loaded on initial `/pdf-compress` visit (e2e request assertion).
- Strong compression at Maximum must measurably shrink an image-heavy PDF (>20%) (e2e assertion).
- Worker timeout or corrupt/encrypted PDF must show a friendly error and offer the original (e2e assertion).
- MEMFS temp files must be cleaned between runs so repeated compressions work (e2e two-run assertion).

---

### Task 1: AGPL-3.0 license and attribution

**Files:**
- Create: `LICENSE`
- Modify: `README.md`

- [ ] **Step 0: Add `frontend/public/_headers`** with `/_astro/*.wasm` -> `Cache-Control: public, max-age=31536000, immutable` (content-hashed WASM rarely changes; JS/CSS/HTML keep Cloudflare's default revalidation).
- [ ] **Step 1: Add full AGPL-3.0-only text** to root `LICENSE` (fetch canonical text from gnu.org/licenses/agpl-3.0.txt).
- [ ] **Step 2: Add license + upstream attribution section** to `README.md` naming Ghostscript/Artifex (AGPL-3.0), qpdf (Apache-2.0), and that the project is AGPL-3.0-only.
- [ ] **Step 3: Verify** `wc -l LICENSE` and `grep -i AGPL README.md`.

### Task 2: Ghostscript WASM worker and strong-compression UI

**Files:**
- Create: `frontend/src/workers/gs-pdf.worker.ts`, `tests/fixtures/image-heavy.pdf`
- Modify: `frontend/package.json`, `frontend/src/pages/pdf-compress.astro`, `frontend/src/pages/docs.astro`, `tests/e2e/app.spec.mjs`, `pnpm-lock.yaml`

**Interfaces:**
- `gs-pdf.worker.ts` accepts `{ bytes: Uint8Array, level: "low" | "recommended" | "maximum" }` and posts back `{ ok: true, bytes }` or `{ ok: false, error }`.
- `/pdf-compress` adds `#strong` button; `#status`, `#result`, `#download`, `#original-download`, `#preview` behavior unchanged for lossless path.

- [ ] **Step 1: Install `@okathira/ghostpdl-wasm@1.1.0`** in frontend (`pnpm --filter edge-toolbox-frontend add @okathira/ghostpdl-wasm@1.1.0`).
- [ ] **Step 2: Create `tests/fixtures/image-heavy.pdf`** containing a high-resolution embedded JPEG (generated with PIL locally, committed as fixture).
- [ ] **Step 3: Write failing e2e tests** in `tests/e2e/app.spec.mjs`:
  - initial `/pdf-compress` load makes no request for `gs.wasm`;
  - upload `image-heavy.pdf`, select `maximum`, click "Strong compression", assert savings >20%, `#download` and `#preview` present;
  - click "Strong compression" again (MEMFS cleanup), assert success;
  - upload corrupt PDF, click "Strong compression", assert friendly error (no raw integer) and `#original-download` visible.
- [ ] **Step 4: Run `timeout 200 pnpm test:e2e -g "PDF compressor"` and confirm failures.**
- [ ] **Step 5: Implement `frontend/src/workers/gs-pdf.worker.ts`**: dynamic `import("@okathira/ghostpdl-wasm")`, resolve `gs.wasm` URL via `new URL("@okathira/ghostpdl-wasm/gs.wasm", import.meta.url).href`, write unique `in.pdf` to MEMFS, `callMain(["-sDEVICE=pdfwrite", "-dPDFSETTINGS=<preset>", "-dNOPAUSE", "-dBATCH", "-sOutputFile=out.pdf", "in.pdf"])`, read `out.pdf`, unlink both files in `finally`, post result; map presets Low `/printer`, Recommended `/ebook`, Maximum `/screen`; 60s timeout.
- [ ] **Step 6: Wire `/pdf-compress`**: add `#strong` button, lazy-create worker on click, show "Loading strong compressor..." status, reuse existing result rendering/original-link/error handling; terminate worker on timeout or error.
- [ ] **Step 7: Update `docs.astro`** describing lossless vs strong compression and AGPL attribution.
- [ ] **Step 8: Verify** full `pnpm test`, `pnpm lint`, `pnpm build`, `wrangler deploy --dry-run` (asset bundle includes lazy `gs.wasm`).
