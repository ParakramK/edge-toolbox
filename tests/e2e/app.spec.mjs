import { expect, test } from "@playwright/test";

test("homepage renders hero, count and catalogue", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "Small tools. Powerful APIs." })).toBeVisible();
  await expect(page.getByText("24 endpoints")).toBeVisible();
  await expect(page.getByText("GET /api/v1/health")).toBeVisible();
  await expect(page.getByRole("link", { name: "Documentation link" }).first()).toBeVisible();
});

test("navigation and documentation page", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("link", { name: "Docs", exact: true }).click();
  await expect(page.getByRole("heading", { name: "API documentation" })).toBeVisible();
  await expect(page.getByText("400 INVALID_PARAMETER")).toBeVisible();
  await expect(page.getByText("24 endpoints documented.")).toBeVisible();
});

test("playground executes live request against the worker", async ({ page }) => {
  await page.goto("/playground");
  await page.getByRole("button", { name: "Send request" }).click();
  await expect(page.locator("#status")).toHaveText("Status: 200 OK");
  await expect(page.locator("#response-body")).toContainText('"status": "ok"');
  await expect(page.locator("#response-headers")).toContainText("content-type");
});

test("playground error state and copy buttons", async ({ page, context }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.goto("/playground");
  await page.locator("#endpoint").selectOption("/api/v1/http-status");
  await page.locator("#params").fill("code=999");
  await page.getByRole("button", { name: "Send request" }).click();
  await expect(page.locator("#status")).toHaveText("Status: 400 Bad Request");
  await expect(page.locator("#response-body")).toContainText("INVALID_PARAMETER");
  await page.getByRole("button", { name: "Copy cURL" }).click();
  await expect(page.getByRole("button", { name: "Copied" })).toBeVisible();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toContain("curl -X GET");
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

test("theme switching and responsive layout", async ({ page }) => {
  await page.goto("/");
  const before = await page.locator("html").getAttribute("data-theme");
  await page.getByRole("button", { name: "Toggle dark and light theme" }).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", before === "dark" ? "light" : "dark");
  await page.setViewportSize({ width: 375, height: 812 });
  await expect(page.getByRole("heading", { name: "Small tools. Powerful APIs." })).toBeVisible();
});
