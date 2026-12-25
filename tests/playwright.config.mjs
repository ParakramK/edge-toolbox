import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "./e2e",
  timeout: 15000,
  expect: { timeout: 5000 },
  use: { baseURL: "http://localhost:18788" },
  webServer: [
    {
      command: "node ../tests/fixtures/doh.mjs",
      url: "http://127.0.0.1:18789/dns-query?name=example.com&type=A",
      timeout: 30000,
      reuseExistingServer: false,
    },
    {
      command: "rm -rf .wrangler/state/v3/ratelimit && pnpm exec wrangler dev --local --env local --port 18788 --var DNS_ENDPOINT:http://127.0.0.1:18789/dns-query",
      cwd: "../backend",
      url: "http://localhost:18788/api/v1/health",
      timeout: 120000,
      reuseExistingServer: false,
    },
  ],
});
