import { describe, expect, it } from "vitest";
const base = process.env.API_BASE ?? "http://localhost:18787";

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
  it("uuid v4 and cache headers", async () => {
    const r = await fetch(`${base}/api/v1/uuid`);
    expect(r.status).toBe(200);
    expect(r.headers.get("cache-control")).toBe("no-store");
    const j = await r.json();
    expect(j.data.uuid).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
  });
  it("random range + invalid input", async () => {
    const j = await (await fetch(`${base}/api/v1/random?min=5&max=7`)).json();
    expect([5, 6, 7]).toContain(j.data.number);
    const bad = await fetch(`${base}/api/v1/random?min=bad`);
    expect(bad.status).toBe(400);
  });
  it("password options + invalid length", async () => {
    const j = await (await fetch(`${base}/api/v1/password?length=20&uppercase=true&numbers=true&symbols=false`)).json();
    expect(j.data.password).toHaveLength(20);
    expect(j.data.password).toMatch(/[A-Z]/);
    expect(j.data.password).toMatch(/[0-9]/);
    expect(j.data.password).not.toMatch(/[!@#$%^&*()_=+[\]{}?-]/);
    expect((await fetch(`${base}/api/v1/password?length=2`)).status).toBe(400);
  });
  it("http-status valid/missing/invalid", async () => {
    expect((await (await fetch(`${base}/api/v1/http-status?code=404`)).json()).data.reason).toBe("Not Found");
    expect((await fetch(`${base}/api/v1/http-status`)).status).toBe(400);
    expect((await fetch(`${base}/api/v1/http-status?code=999`)).status).toBe(400);
  });
  it("qr svg + missing text", async () => {
    const r = await fetch(`${base}/api/v1/qr?text=hello`);
    expect(r.status).toBe(200);
    expect(r.headers.get("content-type")).toContain("image/svg+xml");
    expect(await r.text()).toContain("<svg");
    expect((await fetch(`${base}/api/v1/qr`)).status).toBe(400);
  });
  it("echo/json/base64/url codecs", async () => {
    const e = await fetch(`${base}/api/v1/echo`, { method: "POST", body: "hi", headers: { "Content-Type": "text/plain" } });
    expect((await e.json()).data.body).toBe("hi");
    const j = await fetch(`${base}/api/v1/json`, { method: "POST", body: '{"a":1}' });
    expect((await j.json()).data.a).toBe(1);
    const badj = await fetch(`${base}/api/v1/json`, { method: "POST", body: "{bad" });
    expect(badj.status).toBe(400);
    const enc = await (await fetch(`${base}/api/v1/base64`, { method: "POST", body: "hello" })).json();
    expect(enc.data.result).toBe("aGVsbG8=");
    const dec = await (await fetch(`${base}/api/v1/base64?action=decode`, { method: "POST", body: "aGVsbG8=" })).json();
    expect(dec.data.result).toBe("hello");
    expect((await fetch(`${base}/api/v1/base64?action=decode`, { method: "POST", body: "!!!" })).status).toBe(400);
    const ue = await (await fetch(`${base}/api/v1/url-encode`, { method: "POST", body: "a b&é" })).json();
    const ud = await (await fetch(`${base}/api/v1/url-decode`, { method: "POST", body: ue.data.result })).json();
    expect(ud.data.result).toBe("a b&é");
  });
  it("body limit returns 413", async () => {
    const r = await fetch(`${base}/api/v1/echo`, { method: "POST", body: "x".repeat(65537) });
    expect(r.status).toBe(413);
    expect((await r.json()).error.code).toBe("PAYLOAD_TOO_LARGE");
  });
  it("405 on POST to GET-only M3 routes", async () => {
    expect((await fetch(`${base}/api/v1/uuid`, { method: "POST" })).status).toBe(405);
    expect((await fetch(`${base}/api/v1/echo`)).status).toBe(405);
  });
  it("KV shorten + redirect + validation", async () => {
    const res = await fetch(`${base}/api/v1/shorten`, {
      method: "POST", body: JSON.stringify({ url: "https://example.com/path?a=1", expires_in: 120 }),
    });
    expect(res.status).toBe(200);
    const { id } = (await res.json()).data;
    expect(id).toHaveLength(16);
    const r = await fetch(`${base}/s/${id}`, { redirect: "manual" });
    expect(r.status).toBe(302);
    expect(r.headers.get("location")).toBe("https://example.com/path?a=1");
    expect((await fetch(`${base}/api/v1/shorten`, { method: "POST", body: '{"url":"javascript:alert(1)"}' })).status).toBe(400);
    expect((await fetch(`${base}/api/v1/shorten`, { method: "POST", body: '{"url":"https://example.com","expires_in":1}' })).status).toBe(400);
  });
  it("KV paste create/read + safe headers + validation", async () => {
    const res = await fetch(`${base}/api/v1/paste`, {
      method: "POST", body: JSON.stringify({ content: "<script>alert(1)</script>", expires_in: 120 }),
    });
    expect(res.status).toBe(200);
    const { id } = (await res.json()).data;
    const r = await fetch(`${base}/api/v1/paste/${id}`);
    expect(r.status).toBe(200);
    expect(r.headers.get("content-type")).toContain("text/plain");
    expect(r.headers.get("x-content-type-options")).toBe("nosniff");
    expect(r.headers.get("content-security-policy")).toContain("default-src 'none'");
    expect(await r.text()).toBe("<script>alert(1)</script>");
    expect((await fetch(`${base}/api/v1/paste`, { method: "POST", body: "{}" })).status).toBe(400);
    expect((await fetch(`${base}/api/v1/paste/notanid1234567`)).status).toBe(404);
  });
  it("dns via local DoH fixture: valid, invalid, upstream error, timeout, method", async () => {
    const ok = await fetch(`${base}/api/v1/dns?name=example.com&type=A`);
    expect(ok.status).toBe(200);
    expect(ok.headers.get("cache-control")).toBe("public, max-age=60");
    const j = await ok.json();
    expect(j.data.Status).toBe(0);
    expect(j.data.Answer[0].data).toBe("93.184.216.34");
    expect(j.data.Internal).toBeUndefined();
    expect((await fetch(`${base}/api/v1/dns?name=127.0.0.1`)).status).toBe(400);
    expect((await fetch(`${base}/api/v1/dns?name=example.com&type=ANY`)).status).toBe(400);
    expect((await fetch(`${base}/api/v1/dns`)).status).toBe(400);
    const fail = await fetch(`${base}/api/v1/dns?name=fail.example`);
    expect(fail.status).toBe(502);
    expect((await fail.json()).error.code).toBe("UPSTREAM_ERROR");
    const badBody = await fetch(`${base}/api/v1/dns?name=badbody.example`);
    expect(badBody.status).toBe(502);
    expect((await badBody.json()).error.code).toBe("UPSTREAM_ERROR");
    const slow = await fetch(`${base}/api/v1/dns?name=slow.example`);
    expect(slow.status).toBe(502);
    expect((await fetch(`${base}/api/v1/dns?name=example.com`, { method: "POST" })).status).toBe(405);
  }, 10000);
  it("rate limits password endpoint with 429 envelope and CORS", async () => {
    const headers = { Origin: "http://localhost:4321" };
    let allowed = 0;
    for (let i = 0; i < 100; i++) {
      const r = await fetch(`${base}/api/v1/password?length=8`, { headers });
      if (r.status === 429) break;
      expect(r.status).toBe(200);
      allowed++;
    }
    expect(allowed).toBeGreaterThan(0);
    const limited = await fetch(`${base}/api/v1/password?length=8`, {
      headers: { ...headers, "X-Forwarded-For": "203.0.113.99" },
    });
    expect(limited.status).toBe(429);
    expect(limited.headers.get("cache-control")).toBe("no-store");
    expect(limited.headers.get("access-control-allow-origin")).toBe("http://localhost:4321");
    expect((await limited.json()).error.code).toBe("RATE_LIMITED");
  });
  it("cors preflight only for allowlisted origin", async () => {
    const ok = await fetch(`${base}/api/v1/health`, { method: "OPTIONS", headers: { Origin: "http://localhost:4321" } });
    expect(ok.headers.get("access-control-allow-origin")).toBe("http://localhost:4321");
    const bad = await fetch(`${base}/api/v1/health`, { method: "OPTIONS", headers: { Origin: "https://evil.example" } });
    expect(bad.headers.get("access-control-allow-origin")).toBeNull();
  });
});
