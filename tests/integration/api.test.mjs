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
  it("whoami/ip/geo structure (geo fields omitted locally)", async () => {
    const w = await (await fetch(`${base}/api/v1/whoami`)).json();
    expect(w.success).toBe(true);
    expect(w.data.method).toBe("GET");
    expect(w.data.url).toBe("/api/v1/whoami");
    const ip = await (await fetch(`${base}/api/v1/ip`)).json();
    expect(ip.success).toBe(true);
    expect("ip" in ip.data).toBe(true);
    const geo = await (await fetch(`${base}/api/v1/geo`)).json();
    expect(geo.success).toBe(true);
    expect(typeof geo.data).toBe("object");
  });
  it("headers redacts sensitive, keeps normal", async () => {
    const r = await fetch(`${base}/api/v1/headers`, {
      headers: { Authorization: "Bearer secret", "X-Api-Key": "k123", "X-Custom": "visible" },
    });
    const j = await r.json();
    expect(j.data.Authorization ?? j.data.authorization).toBe("[redacted]");
    expect(Object.values(j.data)).not.toContain("Bearer secret");
    expect(Object.values(j.data)).not.toContain("k123");
    expect(Object.values(j.data)).toContain("visible");
  });
  it("user-agent parsing", async () => {
    const r = await fetch(`${base}/api/v1/user-agent`, {
      headers: { "User-Agent": "Mozilla/5.0 (Windows NT 10.0) Chrome/120" },
    });
    const j = await r.json();
    expect(j.data.browser).toBe("Chrome");
    expect(j.data.operating_system).toBe("Windows");
  });
  it("time/timestamp/timezone + invalid tz 400", async () => {
    const t = await (await fetch(`${base}/api/v1/time?tz=Asia/Kathmandu`)).json();
    expect(t.data.timezone).toBe("Asia/Kathmandu");
    expect(t.data.iso8601).toContain("+05:45");
    const ts = await (await fetch(`${base}/api/v1/timestamp`)).json();
    expect(typeof ts.data.unix_seconds).toBe("number");
    expect(ts.data.timezone).toBe("UTC");
    const tz = await (await fetch(`${base}/api/v1/timezone?tz=UTC`)).json();
    expect(tz.data.utc_offset_seconds).toBe(0);
    const bad = await fetch(`${base}/api/v1/time?tz=Mars/Olympus`);
    expect(bad.status).toBe(400);
    expect((await bad.json()).error.code).toBe("INVALID_PARAMETER");
  });
  it("405 for POST on GET-only M2 routes", async () => {
    const r = await fetch(`${base}/api/v1/whoami`, { method: "POST" });
    expect(r.status).toBe(405);
  });
  it("cors preflight only for allowlisted origin", async () => {
    const ok = await fetch(`${base}/api/v1/health`, { method: "OPTIONS", headers: { Origin: "http://localhost:4321" } });
    expect(ok.headers.get("access-control-allow-origin")).toBe("http://localhost:4321");
    const bad = await fetch(`${base}/api/v1/health`, { method: "OPTIONS", headers: { Origin: "https://evil.example" } });
    expect(bad.headers.get("access-control-allow-origin")).toBeNull();
  });
});
