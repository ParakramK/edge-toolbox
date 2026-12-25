import http from "node:http";

const port = 18789;
http
  .createServer((req, res) => {
    const u = new URL(req.url, `http://127.0.0.1:${port}`);
    const name = u.searchParams.get("name") ?? "";
    const type = u.searchParams.get("type") ?? "A";
    if (name === "slow.example") return;
    if (name === "fail.example") {
      res.writeHead(500, { "Content-Type": "application/json" });
      res.end('{"error":"boom"}');
      return;
    }
    if (name === "badbody.example") {
      res.writeHead(200, { "Content-Type": "application/dns-json" });
      res.end('{"error":"rate limited"}');
      return;
    }
    const typeCode = type === "MX" ? 15 : type === "A" ? 1 : type === "TXT" ? 16 : type;
    res.writeHead(200, { "Content-Type": "application/dns-json" });
    res.end(
      JSON.stringify({
        Status: 0,
        Question: [{ name: `${name}.`, type: typeCode }],
        Answer: [{ name: `${name}.`, type: typeCode, TTL: 60, data: type === "MX" ? "10 msec1.accessworld.net." : "93.184.216.34" }],
        Internal: "must not leak",
      }),
    );
  })
  .listen(port, "127.0.0.1");
