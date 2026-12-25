import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "./e2e",
  timeout: 15000,
  expect: { timeout: 5000 },
  use: { baseURL: "http://localhost:8787" },
  webServer: {
    command: "pnpm exec wrangler dev --local --port 8787",
    cwd: "../backend",
    url: "http://localhost:8787/api/v1/health",
    timeout: 120000,
    reuseExistingServer: false,
  },
});
