import spec from "../../../docs/openapi.json" with { type: "json" };

export function GET() {
  return new Response(JSON.stringify(spec, null, 2), {
    headers: { "Content-Type": "application/json" },
  });
}
