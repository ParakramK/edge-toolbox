import { spawn } from "node:child_process";

const wrangler = new URL("../tests/node_modules/.bin/wrangler", import.meta.url).pathname;
const proc = spawn(wrangler, ["dev", "--local", "--port", "8787"], {
  cwd: new URL("../backend/", import.meta.url).pathname,
  detached: true,
  stdio: ["ignore", "pipe", "pipe"],
});
const killTree = () => { try { process.kill(-proc.pid, "SIGKILL"); } catch { proc.kill("SIGKILL"); } };
let out = "";
proc.stdout.on("data", (d) => (out += d));
proc.stderr.on("data", (d) => (out += d));

const deadline = Date.now() + 300_000;
let up = false;
while (Date.now() < deadline) {
  if (proc.exitCode !== null) break;
  try {
    const r = await fetch("http://localhost:8787/api/v1/health");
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

const vitest = new URL("../tests/node_modules/.bin/vitest", import.meta.url).pathname;
const test = spawn(vitest, ["run", "--config", "vitest.config.mjs"], {
  cwd: new URL("../tests/", import.meta.url).pathname,
  stdio: "inherit",
});
const code = await new Promise((r) => test.on("close", r));
killTree();
process.exit(code ?? 1);
