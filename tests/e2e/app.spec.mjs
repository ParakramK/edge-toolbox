import { expect, test } from "@playwright/test";

test("homepage renders hero, count and catalogue", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "Small tools. Powerful APIs." })).toBeVisible();
  await expect(page.getByText("20 endpoints")).toBeVisible();
  await expect(page.getByText("GET /api/v1/health")).toBeVisible();
  await expect(page.getByRole("link", { name: "Documentation link" }).first()).toBeVisible();
});

test("navigation and documentation page", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("link", { name: "Docs", exact: true }).click();
  await expect(page.getByRole("heading", { name: "API documentation" })).toBeVisible();
  await expect(page.getByText("400 INVALID_PARAMETER")).toBeVisible();
  await expect(page.getByText("20 endpoints documented.")).toBeVisible();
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

test("theme switching and responsive layout", async ({ page }) => {
  await page.goto("/");
  const before = await page.locator("html").getAttribute("data-theme");
  await page.getByRole("button", { name: "Toggle dark and light theme" }).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", before === "dark" ? "light" : "dark");
  await page.setViewportSize({ width: 375, height: 812 });
  await expect(page.getByRole("heading", { name: "Small tools. Powerful APIs." })).toBeVisible();
});
