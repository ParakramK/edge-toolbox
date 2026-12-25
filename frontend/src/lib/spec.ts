import spec from "../../../docs/openapi.json" with { type: "json" };

export interface Endpoint {
  method: string;
  path: string;
  summary: string;
  tag: string;
  params: { name: string; required?: boolean; description?: string }[];
  hasBody: boolean;
}

const catalog: Endpoint[] = [];
for (const [path, item] of Object.entries(spec.paths)) {
  for (const [method, op] of Object.entries(item as Record<string, any>)) {
    catalog.push({
      method: method.toUpperCase(),
      path,
      summary: op.summary,
      tag: op.tags[0],
      params: op.parameters ?? [],
      hasBody: Boolean(op.requestBody),
    });
  }
}

export const endpoints = catalog;
export const categories = [...new Set(catalog.map((e) => e.tag))].map((tag) => ({
  tag,
  items: catalog.filter((e) => e.tag === tag),
}));

export function anchor(e: Endpoint): string {
  return `ep-${e.method.toLowerCase()}-${e.path.replace(/\W+/g, "-")}`;
}

export function exampleResponse(e: Endpoint): string {
  const response = (spec.paths[e.path] as Record<string, any>)[e.method.toLowerCase()].responses["200"];
  const example = response?.content?.["application/json"]?.example;
  return JSON.stringify(example ?? { success: true, data: {} }, null, 2);
}

export function exampleRequest(e: Endpoint, base = "http://localhost:8787"): string {
  const query = e.params.length
    ? "?" + e.params.map((p) => `${p.name}=${p.name === "text" ? "hello" : p.name === "code" ? "404" : "..."}`).join("&")
    : "";
  const body = e.hasBody ? ` \\\n  -d 'hello'` : "";
  return `curl -X ${e.method} "${base}${e.path}${query}"${body}`;
}
