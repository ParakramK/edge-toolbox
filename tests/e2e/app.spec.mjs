import { expect, test } from "@playwright/test";
import { makeInvalid, makeJpeg, makePng, makeTinyPng } from "../fixtures/images.mjs";
import { readFileSync } from "node:fs";

const samplePdf = readFileSync(new URL("../fixtures/sample.pdf", import.meta.url));
const compressedPdf = readFileSync(new URL("../fixtures/compressed.pdf", import.meta.url));
const imageHeavyPdf = readFileSync(new URL("../fixtures/image-heavy.pdf", import.meta.url));
const encryptedPdf = readFileSync(new URL("../fixtures/encrypted.pdf", import.meta.url));

test("homepage renders hero and tool cards", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "Small tools. Powerful APIs." })).toBeVisible();
  await expect(page.getByRole("link", { name: "PDF compressor" })).toBeVisible();
  await expect(page.getByRole("link", { name: "Image compressor" })).toBeVisible();
  await expect(page.getByRole("link", { name: "URL shortener" })).toBeVisible();
  await expect(page.getByRole("navigation").getByRole("link", { name: "Paste", exact: true })).toBeVisible();
  await expect(page.getByRole("link", { name: "OpenAPI" })).toBeVisible();
});

test("navigation and documentation page", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("navigation").getByRole("link", { name: "Docs", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Documentation" })).toBeVisible();
  await expect(page.getByText("INVALID_PARAMETER").first()).toBeVisible();
  await expect(page.getByText("/openapi.json")).toBeVisible();
});

test("browser tools: JSON format, SHA-256 and MD5 vectors, JWT decode", async ({ page }) => {
  await page.goto("/tools?tool=json-format");
  await page.locator("#input").fill('{"b":1}');
  await page.getByRole("button", { name: "Run" }).click();
  await expect(page.locator("#output")).toContainText('"b": 1');

  await page.goto("/tools?tool=sha256");
  await page.locator("#input").fill("abc");
  await page.getByRole("button", { name: "Run" }).click();
  await expect(page.locator("#output")).toContainText("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");

  await page.goto("/tools?tool=md5");
  await page.locator("#input").fill("abc");
  await page.getByRole("button", { name: "Run" }).click();
  await expect(page.locator("#output")).toContainText("900150983cd24fb0d6963f7d28e17f72");

  await page.goto("/tools?tool=jwt-decode");
  // header {"alg":"HS256","typ":"JWT"} payload {"sub":"1234567890"}
  await page.locator("#input").fill("eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.sig");
  await page.getByRole("button", { name: "Run" }).click();
  await expect(page.locator("#output")).toContainText('"sub":"1234567890"');
  await expect(page.locator("#output")).toContainText("not verified");

  await page.locator("#input").fill("not-a-jwt");
  await page.getByRole("button", { name: "Run" }).click();
  await expect(page.locator("#status")).toContainText("Error:");
});

test("analysis tools: equation solver, log analyzer, CSV sums, binary inspector", async ({ page }) => {
  await page.goto("/tools?tool=equation-solve");
  await page.locator("#input").fill("1,-3,2");
  await page.getByRole("button", { name: "Run" }).click();
  await expect(page.locator("#output")).toContainText('"degree": 2');
  const out = await page.locator("#output").textContent();
  const data = JSON.parse(out);
  const reals = data.roots.map((r) => r.real).sort((a, b) => a - b);
  expect(Math.abs(reals[0] - 1)).toBeLessThan(1e-6);
  expect(Math.abs(reals[1] - 2)).toBeLessThan(1e-6);

  await page.goto("/tools?tool=log-analyze");
  await page.locator("#input").fill("2026-01-01T00:00:00 INFO started\n2026-01-01T00:00:01 ERROR failed 42\n2026-01-01T00:00:02 ERROR failed 43");
  await page.getByRole("button", { name: "Run" }).click();
  await expect(page.locator("#output")).toContainText('"lines": 3');
  await expect(page.locator("#output")).toContainText('"ERROR": 2');

  await page.goto("/tools?tool=csv-process");
  await page.locator("#input").fill("name,score\na,3\nb,4");
  await page.getByRole("button", { name: "Run" }).click();
  await expect(page.locator("#output")).toContainText('"sum": 7');

  await page.goto("/tools?tool=binary-inspect");
  await page.locator("#input").fill("7f454c46020001000000000000000000");
  await page.getByRole("button", { name: "Run" }).click();
  await expect(page.locator("#output")).toContainText("ELF");
});

test("rust utilities: CIDR, semver, SQL formatter, and worker-served Swagger UI", async ({ page }) => {
  await page.goto("/tools?tool=cidr");
  await page.locator("#input").fill("192.168.1.0/24");
  await page.getByRole("button", { name: "Run" }).click();
  await expect(page.locator("#output")).toContainText('"broadcast": "192.168.1.255"');

  await page.goto("/tools?tool=sql-format");
  await page.locator("#input").fill("select id from users where age > 3");
  await page.getByRole("button", { name: "Run" }).click();
  await expect(page.locator("#output")).toContainText("FROM users");

  const res = await page.request.get("/swagger");
  expect(res.status()).toBe(200);
  expect(await res.text()).toContain("swagger-ui-bundle");
  const spec = await page.request.get("/openapi.json");
  expect(((await spec.json()).servers[0].url)).toBe("/");
});

test("paste viewer renders Markdown with syntax highlighting and blocks raw HTML", async ({ page, request }) => {
  const create = await request.post("http://localhost:18788/api/v1/paste", {
    data: {
      content: "# Hello\n\n```rust\nfn main() {}\n```\n\n<script>window.__xss = 1</script>\n",
      expires_in: 120,
    },
  });
  expect(create.status()).toBe(200);
  const id = (await create.json()).data.id;
  await page.goto(`/paste?id=${id}`);
  await expect(page.getByRole("heading", { name: "Hello" })).toBeVisible();
  await expect(page.locator("#output code.language-rust")).toBeVisible();
  expect(await page.evaluate(() => window.__xss)).toBeUndefined();
  expect(await page.locator("#output script").count()).toBe(0);
});

test("shareable /view-paste/:id shows only rendered content", async ({ page, request }) => {
  const create = await request.post("http://localhost:18788/api/v1/paste", {
    data: { content: "# Shared paste\n\n```python\nprint(1)\n```", expires_in: 120 },
  });
  const id = (await create.json()).data.id;
  await page.goto(`/view-paste/${id}`);
  await expect(page.getByRole("heading", { name: "Shared paste" })).toBeVisible();
  await expect(page.locator("#content code.language-python")).toBeVisible();
  await expect(page.getByRole("button")).toHaveCount(0);
  await expect(page.getByRole("navigation")).toHaveCount(0);
  await expect(page.locator("input, textarea")).toHaveCount(0);
});

test("DNS UI resolves a domain and renders answers", async ({ page }) => {
  await page.goto("/dns");
  await page.locator("#name").fill("example.com");
  await page.getByRole("button", { name: "Resolve" }).click();
  await expect(page.locator("#status")).toContainText("Status 0");
  await expect(page.getByRole("cell", { name: "93.184.216.34" })).toBeVisible();
  await page.locator("#type").selectOption("MX");
  await page.locator("#name").fill("example.com");
  await page.getByRole("button", { name: "Resolve" }).click();
  await expect(page.getByRole("cell", { name: "MX", exact: true })).toBeVisible();
  await expect(page.getByRole("cell", { name: "15", exact: true })).toHaveCount(0);
  await page.locator("#name").fill("fail.example");
  await page.getByRole("button", { name: "Resolve" }).click();
  await expect(page.locator("#status")).toContainText("Error:");
});

test("shorten UI creates a working short link", async ({ page, context }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.goto("/shorten");
  await page.locator("#url").fill("https://example.com/docs");
  await page.getByRole("button", { name: "Shorten URL" }).click();
  await expect(page.locator("#status")).toContainText("Created");
  const link = await page.locator("#result").textContent();
  expect(link).toMatch(/\/s\/[A-Za-z0-9_-]{16}$/);
  await page.getByRole("button", { name: "Copy short link" }).click();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(link);
  const res = await page.request.get(link, { maxRedirects: 0 });
  expect(res.status()).toBe(302);
  expect(res.headers()["location"]).toBe("https://example.com/docs");
});

test("paste UI creates a paste and renders Markdown", async ({ page }) => {
  await page.goto("/paste");
  await page.locator("#content").fill("# From UI\n\n```js\nconst x = 1;\n```");
  await page.getByRole("button", { name: "Create paste" }).click();
  await expect(page.locator("#create-status")).toContainText("Created:");
  await expect(page.getByRole("heading", { name: "From UI" })).toBeVisible();
  await expect(page.locator("#output code.language-js")).toBeVisible();
});

test("image compressor compresses multiple files and produces a ZIP", async ({ page }) => {
  await page.goto("/image-compress");
  await page.locator("#files").setInputFiles([
    { name: "noise.png", mimeType: "image/png", buffer: makePng() },
    { name: "photo.jpg", mimeType: "image/jpeg", buffer: makeJpeg() },
  ]);
  await page.locator("#quality").fill("0.5");
  await page.getByRole("button", { name: "Compress images" }).click();
  await expect(page.locator("#status")).toContainText("2 file(s)");
  await expect(page.locator("#results tbody tr")).toHaveCount(2);
  await expect(page.locator("#results")).toContainText("%");
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Download ZIP" }).click(),
  ]);
  expect(download.suggestedFilename()).toBe("compressed.zip");
  const path = await download.path();
  const { unzipSync } = await import("fflate");
  const fs = await import("node:fs/promises");
  const entries = unzipSync(new Uint8Array(await fs.readFile(path)));
  expect(Object.keys(entries).sort()).toEqual(["noise.png", "photo.jpg"]);
});

test("image compressor preserves aspect ratio and reports invalid files", async ({ page }) => {
  await page.goto("/image-compress");
  await page.locator("#files").setInputFiles({ name: "bad.jpg", mimeType: "image/jpeg", buffer: makeInvalid() });
  await page.getByRole("button", { name: "Compress images" }).click();
  await expect(page.locator("#status")).toContainText("Error:");
  await page.locator("#files").setInputFiles({ name: "noise.png", mimeType: "image/png", buffer: makePng() });
  await page.locator("#width").fill("80");
  await page.getByRole("button", { name: "Compress images" }).click();
  await expect(page.locator("#status")).toContainText("80x80");
});

test("PDF compressor reduces size, previews and offers download", async ({ page }) => {
  await page.goto("/pdf-compress");
  await page.locator("#files").setInputFiles({ name: "sample.pdf", mimeType: "application/pdf", buffer: samplePdf });
  await page.locator("#level").selectOption("recommended");
  await page.getByRole("button", { name: "Compress PDF" }).click();
  await expect(page.locator("#status")).toContainText("saved", { timeout: 60000 });
  await expect(page.locator("#result")).toContainText("%");
  await expect(page.locator("#preview")).toHaveAttribute("src", /^blob:/);
  await expect(page.locator("#download")).toHaveAttribute("download", "sample.pdf");
});

test("PDF compressor reports invalid and encrypted PDFs clearly and offers original", async ({ page }) => {
  await page.goto("/pdf-compress");
  await page.locator("#files").setInputFiles({ name: "bad.pdf", mimeType: "application/pdf", buffer: makeInvalid() });
  await page.getByRole("button", { name: "Compress PDF" }).click();
  await expect(page.locator("#status")).toContainText("Error:", { timeout: 20000 });
  await page.locator("#files").setInputFiles({ name: "locked.pdf", mimeType: "application/pdf", buffer: encryptedPdf });
  await page.getByRole("button", { name: "Compress PDF" }).click();
  await expect(page.locator("#status")).toContainText(/encrypted|corrupted|damaged|password/i, { timeout: 60000 });
  expect(await page.locator("#status").textContent()).not.toMatch(/Error: \d+/);
  await expect(page.locator("#original-download")).toBeVisible();
});

test("PDF compressor loads WASM lazily, honors selected level, and cleans temp files", async ({ page }) => {
  const wasmRequests = [];
  page.on("request", (req) => { if (/\/gs-[^/]+\.wasm/.test(req.url())) wasmRequests.push(req.url()); });
  await page.goto("/pdf-compress");
  expect(wasmRequests).toHaveLength(0);
  await page.locator("#files").setInputFiles({ name: "image-heavy.pdf", mimeType: "application/pdf", buffer: imageHeavyPdf });
  await page.locator("#level").selectOption("low");
  await page.getByRole("button", { name: "Compress PDF" }).click();
  await expect(page.locator("#status")).toContainText(/saved|added/, { timeout: 60000 });
  expect(wasmRequests.length).toBeGreaterThan(0);
  const lowPct = Number((await page.locator("#result").textContent()).match(/(-?\d+)%/)[1]);
  await expect(page.locator("#download")).toBeVisible();
  await expect(page.locator("#preview")).toHaveAttribute("src", /^blob:/);
  await page.locator("#level").selectOption("maximum");
  await page.getByRole("button", { name: "Compress PDF" }).click();
  await expect(page.locator("#status")).toContainText(/saved|added/, { timeout: 60000 });
  const maxPct = Number((await page.locator("#result").textContent()).match(/(-?\d+)%/)[1]);
  expect(maxPct).toBeGreaterThan(lowPct);
  expect(maxPct).toBeLessThan(96);
});

test("PDF compressor offers the original when output is larger", async ({ page }) => {
  await page.goto("/pdf-compress");
  await page.locator("#files").setInputFiles({ name: "compact.pdf", mimeType: "application/pdf", buffer: compressedPdf });
  await page.getByRole("button", { name: "Compress PDF" }).click();
  await expect(page.locator("#status")).toContainText(/(saved|added)/, { timeout: 60000 });
  await expect(page.locator("#original-download")).toBeVisible();
});

test("image compressor reports invalid files in mixed batches and warns when resized output grows", async ({ page }) => {
  await page.goto("/image-compress");
  await page.locator("#files").setInputFiles([
    { name: "bad.jpg", mimeType: "image/jpeg", buffer: makeInvalid() },
    { name: "tiny.png", mimeType: "image/png", buffer: makeTinyPng() },
  ]);
  await page.getByRole("button", { name: "Compress images" }).click();
  await expect(page.locator("#status")).toContainText("bad.jpg", { timeout: 20000 });
  await expect(page.locator("#status")).toContainText("failed");
  await page.locator("#files").setInputFiles({ name: "tiny.png", mimeType: "image/png", buffer: makeTinyPng() });
  await page.locator("#width").fill("400");
  await page.getByRole("button", { name: "Compress images" }).click();
  await expect(page.locator("#status")).toContainText("larger", { timeout: 20000 });
  await expect(page.locator("#results a[data-original]")).toBeVisible();
});

test("theme switching and responsive layout", async ({ page }) => {
  await page.goto("/");
  const before = await page.locator("html").getAttribute("data-theme");
  await page.getByRole("button", { name: "Toggle dark and light theme" }).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", before === "dark" ? "light" : "dark");
  await page.setViewportSize({ width: 375, height: 812 });
  await expect(page.getByRole("heading", { name: "Small tools. Powerful APIs." })).toBeVisible();
});
