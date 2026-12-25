import MarkdownIt from "markdown-it";
import hljs from "highlight.js/lib/core";
import bash from "highlight.js/lib/languages/bash";
import css from "highlight.js/lib/languages/css";
import json from "highlight.js/lib/languages/json";
import javascript from "highlight.js/lib/languages/javascript";
import python from "highlight.js/lib/languages/python";
import rust from "highlight.js/lib/languages/rust";
import typescript from "highlight.js/lib/languages/typescript";
import xml from "highlight.js/lib/languages/xml";
import yaml from "highlight.js/lib/languages/yaml";
import "highlight.js/styles/github.css";

for (const [name, lang] of Object.entries({ bash, css, json, javascript, python, rust, typescript, xml, yaml })) {
  hljs.registerLanguage(name, lang);
}

const md = new MarkdownIt({
  html: false,
  linkify: false,
  typographer: false,
  highlight(code, lang) {
    const language = lang && hljs.getLanguage(lang) ? lang : null;
    const html = language ? hljs.highlight(code, { language }).value : hljs.highlightAuto(code).value;
    const cls = language ? ` class="language-${language.replace(/[^a-z0-9_-]/gi, "")}"` : "";
    return `<pre class="hljs"><code${cls}>${html}</code></pre>`;
  },
});
md.validateLink = (url) => /^(https?:|mailto:|#|\/)/i.test(url);

export function looksLikeMarkdown(text: string): boolean {
  return /^#{1,6}\s|^```|^[-*+]\s|^>\s|\*\*[^*]+\*\*|\[[^\]]+\]\(https?:/m.test(text);
}

export function renderPaste(out: HTMLElement, raw: string, renderMd: boolean): void {
  if (renderMd && looksLikeMarkdown(raw)) {
    out.innerHTML = md.render(raw);
  } else if (raw) {
    const pre = document.createElement("pre");
    const code = document.createElement("code");
    code.textContent = raw;
    pre.className = "hljs";
    pre.appendChild(code);
    out.replaceChildren(pre);
    try { hljs.highlightElement(code); } catch {}
  } else {
    out.textContent = "";
  }
}
