import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "./e2e",
  timeout: 15000,
  expect: { timeout: 5000 },
  use: { baseURL: "http://localhost:18788" },
  webServer: {
    command: "pnpm exec wrangler dev --local --env local --port 18788",
    cwd: "../backend",
    url: "http://localhost:18788/api/v1/health",
    timeout: 120000,
    reuseExistingServer: false,
  },
});
