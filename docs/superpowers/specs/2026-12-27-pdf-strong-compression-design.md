# Design: hybrid PDF compression (qpdf + opt-in Ghostscript)

## Intent
Make PDF compression actually shrink image-heavy PDFs while keeping the default path fast, private and small. User picked hybrid (approach 3), accepting the AGPL-3.0 consequence of bundling Ghostscript WASM in an open-source project.

## Goals
- Keep current qpdf lossless structural optimization as the immediate "Optimize (lossless)" action.
- Add an opt-in "Strong compression" action that downsamples/recompresses embedded images via Ghostscript WASM, loaded only when clicked.
- Preserve Low / Recommended / Maximum semantics with clear quality expectations; show original/compressed sizes, savings, preview and download, plus original download when output is larger or fails.

## Non-goals
- No server-side PDF processing or uploads.
- No automatic loading of the 16 MB Ghostscript asset on page load.
- No changing the lossless preset's behavior.

## Approaches
- **Hybrid (chosen):** qpdf-run (Apache-2.0, 1.8 MB) for lossless fast path; `@okathira/ghostpdl-wasm` (AGPL-3.0, ~15.6 MB unpacked, npm provenance, typed ESM) loaded lazily in a Web Worker for strong compression. Only viable browser route with real image downsampling; cost is AGPL-3.0 licensing and a large on-demand download.
- **Ghostscript-only:** simpler code but loads 16 MB for every PDF and still AGPL.
- **qpdf-only:** no license change but negligible savings on photo PDFs (rejected by user).

## Design
1. `/pdf-compress` gains a second action: "Strong compression (larger download)" plus the existing level selector. Lossless action remains default.
2. Strong path sends `{ bytes, level }` to a dedicated Web Worker (`frontend/src/workers/gs-pdf.worker.ts`) that dynamically imports `@okathira/ghostpdl-wasm`, loads `gs.wasm` as a binary asset, writes unique `in.pdf` to MEMFS, runs `callMain` with `-sDEVICE=pdfwrite`, `-dNOPAUSE`, `-dBATCH`, `-dPDFSETTINGS=<preset>`, `-sOutputFile=out.pdf`, reads `out.pdf`, unlinks temp files, and returns bytes.
3. Presets: Low `/printer` (300 dpi), Recommended `/ebook` (150 dpi), Maximum `/screen` (72 dpi). Document that these reduce embedded image resolution and can lose detail.
4. Status shows which engine ran and savings; errors are friendly (never raw exception pointers) and always offer the original PDF download. Timeout 60s; cancel/terminate worker on failure.
5. **License:** add root `LICENSE` = AGPL-3.0-only with attribution to Ghostscript/Artifex and qpdf; update README license section. This is required to distribute the Ghostscript WASM asset with the project.
6. **Tests:** Playwright e2e with a fixture PDF containing an embedded high-resolution JPEG, asserting lossless path still works, strong path produces a significantly smaller file (>20% reduction at Maximum), preview/download/original links work, and failure shows friendly error.

## Constraints
- Ghostscript WASM ~15.6 MB unpacked; Vite emits it as a separate asset only fetched when the worker starts.
- Workers Static Assets serving the `.wasm` asset; verify bundle size and that CI/e2e can fetch it locally.
- AGPL-3.0 applies to the distributed project; confirm before implementing if this is acceptable.

## What's left
Implementation plan after design approval.
