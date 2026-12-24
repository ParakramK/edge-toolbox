import { describe, expect, it } from "vitest";
const base = "http://localhost:8787";

describe("worker http", () => {
  it("health", async () => {
    const r = await fetch(`${base}/api/v1/health`);
    expect(r.status).toBe(200);
    expect(r.headers.get("content-type")).toContain("application/json");
    expect(await r.json()).toEqual({ success: true, data: { status: "ok" } });
  });
  it("version", async () => {
    const r = await fetch(`${base}/api/v1/version`);
    expect(r.status).toBe(200);
    const j = await r.json();
    expect(j.data.name).toBe("edge-toolbox");
  });
  it("404 envelope", async () => {
    const r = await fetch(`${base}/api/v1/nope`);
    expect(r.status).toBe(404);
    expect((await r.json()).error.code).toBe("NOT_FOUND");
  });
  it("405 on wrong method", async () => {
    const r = await fetch(`${base}/api/v1/health`, { method: "POST" });
    expect(r.status).toBe(405);
  });
  it("cors preflight only for allowlisted origin", async () => {
    const ok = await fetch(`${base}/api/v1/health`, { method: "OPTIONS", headers: { Origin: "http://localhost:4321" } });
    expect(ok.headers.get("access-control-allow-origin")).toBe("http://localhost:4321");
    const bad = await fetch(`${base}/api/v1/health`, { method: "OPTIONS", headers: { Origin: "https://evil.example" } });
    expect(bad.headers.get("access-control-allow-origin")).toBeNull();
  });
});
