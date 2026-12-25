import { spawn } from "node:child_process";
import { rmSync } from "node:fs";

rmSync(new URL("../backend/.wrangler/state/v3/ratelimit", import.meta.url), { recursive: true, force: true });

const port = process.env.API_PORT ?? "18787";
const base = `http://localhost:${port}`;
const fixture = spawn(process.execPath, ["tests/fixtures/doh.mjs"], { stdio: "ignore" });
const wrangler = new URL("../node_modules/.bin/wrangler", import.meta.url).pathname;
const proc = spawn(wrangler, ["dev", "--local", "--env", "local", "--port", port, "--var", "DNS_ENDPOINT:http://127.0.0.1:18789/dns-query"], {
  cwd: new URL("../backend/", import.meta.url).pathname,
  detached: true,
  stdio: ["ignore", "pipe", "pipe"],
});
const killTree = () => {
  try { process.kill(-proc.pid, "SIGKILL"); } catch { proc.kill("SIGKILL"); }
  fixture.kill("SIGKILL");
};
process.on("SIGTERM", () => { killTree(); process.exit(0); });
process.on("SIGINT", () => { killTree(); process.exit(0); });
process.on("exit", killTree);
let out = "";
proc.stdout.on("data", (d) => (out += d));
proc.stderr.on("data", (d) => (out += d));

const deadline = Date.now() + 300_000;
let up = false;
while (Date.now() < deadline) {
  if (proc.exitCode !== null) break;
  try {
    const r = await fetch(`${base}/api/v1/health`);
    if (r.ok) { up = true; break; }
  } catch {}
  await new Promise((r) => setTimeout(r, 2000));
}
if (!up) {
  console.error("Worker failed to start:\n" + out.slice(-4000));
  killTree();
  process.exit(1);
}
console.log("Worker ready");

const vitest = new URL("../node_modules/.bin/vitest", import.meta.url).pathname;
const test = spawn(vitest, ["run", "--config", "vitest.config.mjs"], {
  cwd: new URL("../tests/", import.meta.url).pathname,
  env: { ...process.env, API_BASE: base },
  stdio: "inherit",
});
const code = await new Promise((r) => test.on("close", r));
killTree();
process.exit(code ?? 1);
