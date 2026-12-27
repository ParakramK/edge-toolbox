# Design: browser-side Image and PDF compressors

## Intent
Add two developer-facing compression tools to Edge Toolbox without file uploads: Image Compressor and PDF Compressor, with simple workflows, size reporting, and downloads.

## Goals
- Compress JPG/JPEG/PNG/WebP images in the browser, multiple at once, with quality slider, optional resize (preserving aspect ratio), individual and ZIP download, and original/compressed size + savings display.
- Compress PDFs in the browser with Low / Recommended / Maximum levels, original/compressed sizes, percentage saved, preview and download, preserving page dimensions and readability.
- Keep processing client-side so files never leave the user's device and Workers CPU/memory/body limits do not apply.
- Load large compression code only on the two tool pages.

## Non-goals
- No server-side file upload or storage (no KV/R2 for files).
- No rasterizing PDFs or degrading embedded PDF image quality at Maximum in the first pass.
- No new API endpoints in `/api/v1` for compression.
- No accounts or server-side jobs.

## Constraints
- Current project: Astro static frontend served by the Rust Worker via Workers Static Assets; `run_worker_first = ["/api/*", "/view-paste/*"]`, so new static pages need no Worker changes.
- Workers runtime has tight CPU/memory limits; backend compression of real files is unreliable.
- Spec principle "minimal frontend JavaScript" is intentionally relaxed on `/image-compress` and `/pdf-compress` only.
- Browser compression capability is limited (notably PDF image downsampling and PNG optimization without WASM); revisit backend or external-worker options in a later milestone if needed.

## Approaches
- **A. Browser-only (chosen):** Canvas encoders + `fflate` ZIP for images; `qpdf-wasm` structural optimization for PDF. No uploads, no Worker cost, private by default. Tradeoff: large client assets on those pages, and PDF Maximum stays lossless.
- **B. Rust Worker backend:** upload to Rust crates; hits CPU/memory/body limits and inflates the Worker wasm bundle.
- **C. Hybrid:** browser images + Worker PDFs; combines both costs without solving the hard PDF case.

## Design
1. **Image Compressor first** (`/image-compress`): drop zone + file picker, accept `image/jpeg,image/png,image/webp`; quality slider (default 0.8); optional width/height inputs with aspect ratio preserved; per-file results table (original bytes, compressed bytes, % saved); individual download links + "Download all as ZIP" via `fflate`; format preserved where browser encoder supports it (PNG re-encoded via canvas may be larger - show honest warning if output exceeds input and offer original). All parsing/encoding in browser; no files uploaded.
2. **PDF Compressor second** (`/pdf-compress`): drop zone + file picker, accept `application/pdf`; levels Low / Recommended / Maximum mapped to `qpdf-wasm` structural options (object streams, stream compression, content normalization); results show original/compressed bytes and % saved, inline preview (object URL in iframe/embed) and download; if compression increases size or qpdf fails on a malformed/encrypted PDF, show a clear error and offer the original. Page dimensions and vectors/fonts untouched.
3. **UI:** match existing Astro `Base.astro` layout, dark/light theme, responsive cards, accessible labels and `role="status"` regions; add nav links and docs entries.
4. **Testing:** Playwright e2e against the static pages with generated fixture images/PDFs (small JPEG/PNG/WebP and a valid multi-page PDF), asserting size display, savings, download/ZIP, and error states. No live Worker dependency required for compression itself.

## What's left
- Validate the exact `qpdf-wasm` package/browser compatibility and bundle size before implementing PDF Compressor; if too heavy or unreliable, report and propose an alternative before building.
- Re-evaluate backend options in a later milestone if browser-side limits become a product blocker.
