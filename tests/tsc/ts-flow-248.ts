// A markdown converter and a table printer written with few types.
type Inline = { kind: "text" | "code" | "strong" | "em"; text: string } | { kind: "link"; text: string; href: string };
function inlines(src: string) {
  const out = [];
  const re = /`([^`]+)`|\*\*(.+?)\*\*|\*(.+?)\*|\[([^\]]+)\]\(([^)]+)\)/g;
  let last = 0;
  for (const m of src.matchAll(re)) {
    if (m.index > last) out.push({ kind: "text", text: src.slice(last, m.index) } as Inline);
    if (m[1] !== undefined) out.push({ kind: "code", text: m[1] } as Inline);
    else if (m[2] !== undefined) out.push({ kind: "strong", text: m[2] } as Inline);
    else if (m[3] !== undefined) out.push({ kind: "em", text: m[3] } as Inline);
    else out.push({ kind: "link", text: m[4], href: m[5] } as Inline);
    last = m.index + m[0].length;
  }
  if (last < src.length) out.push({ kind: "text", text: src.slice(last) } as Inline);
  return out;
}
const esc = (s: string) => s.replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!);
const render = (xs: Inline[]): string => xs.map(x => { switch (x.kind) { case "text": return esc(x.text); case "code": return `<code>${esc(x.text)}</code>`; case "link": return `<a href="${esc(x.href)}">${esc(x.text)}</a>`; default: return `<${x.kind}>${render(inlines(x.text))}</${x.kind}>`; } }).join("");
function convert(md: string) {
  const html = [], toc = [], lines = md.split("\n");
  let para = [];
  const flush = () => { if (para.length) html.push(`<p>${render(inlines(para.join(" ")))}</p>`); para = []; };
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const h = /^(#{1,3})\s+(.*)$/.exec(line);
    if (h) { flush(); const id = h[2].toLowerCase().replace(/\W+/g, "-"); toc.push({ level: h[1].length, id, title: h[2] }); html.push(`<h${h[1].length} id="${id}">${render(inlines(h[2]))}</h${h[1].length}>`); }
    else if (/^[-*] /.test(line)) { flush(); const items = []; while (i < lines.length && /^[-*] /.test(lines[i])) items.push(lines[i++].slice(2)); i--; html.push("<ul>", ...items.map(t => `  <li>${render(inlines(t))}</li>`), "</ul>"); }
    else if (line.startsWith("```")) { flush(); const code = []; const lang = line.slice(3); while (++i < lines.length && !lines[i].startsWith("```")) code.push(lines[i]); html.push(`<pre${lang && ` class="${lang}"`}>${esc(code.join("\n"))}</pre>`); }
    else if (line.includes("|") && /^[\s|:-]+$/.test(lines[i + 1] ?? "")) { flush(); const cells = (l: string) => l.split("|").map(c => c.trim()).filter(Boolean); const head = cells(line), rows = []; i += 2; while (i < lines.length && lines[i].includes("|")) rows.push(cells(lines[i++])); i--; html.push(table(head, rows)); }
    else if (line.trim() === "") flush(); else para.push(line.trim());
  }
  flush();
  return { html: html.join("\n"), toc };
}
const table = (head: string[], rows: string[][]) => ["<table>", `  <tr>${head.map(h => `<th>${h}</th>`).join("")}</tr>`, ...rows.map(r => `  <tr>${r.map(c => `<td>${render(inlines(c))}</td>`).join("")}</tr>`), "</table>"].join("\n");
const { html, toc } = convert(["# Hello *world*", "", "Some `code <b>` and **bold *nested***", "with a [link](http://x.y/?a=1&b=2).", "", "- one", "- **two**", "", "```ts", "const a = 1 < 2;", "```", "## Table", "| a | b |", "|---|:-:|", "| 1 | *x* |", "| 2 | y |", "end"].join("\n"));
console.log(html); console.log(toc, toc.map(t => "  ".repeat(t.level - 1) + t.title).join("\n"));
function print(rows: Record<string, string | number>[]) {
  const cols = [], widths = [];
  for (const r of rows) for (const k of Object.keys(r)) if (!cols.includes(k)) cols.push(k);
  for (const c of cols) widths.push(Math.max(c.length, ...rows.map(r => String(r[c] ?? "").length)));
  const line = (cells: string[]) => cells.map((c, i) => c.padEnd(widths[i])).join(" | ").trimEnd();
  return [line(cols), widths.map(w => "-".repeat(w)).join("-+-"), ...rows.map(r => line(cols.map(c => String(r[c] ?? ""))))].join("\n");
}
console.log(print([{ name: "ann", age: 31 }, { name: "bob", city: "Oslo" }]));
const stats = (xs: number[]) => { const sorted = [...xs].sort((a, b) => a - b), modes = []; const seen = new Map<number, number>(); let best = 0; for (const x of sorted) { const n = (seen.get(x) ?? 0) + 1; seen.set(x, n); best = Math.max(best, n); } for (const [x, n] of seen) if (n === best) modes.push(x); return { median: sorted[sorted.length >> 1], modes }; };
console.log(stats([3, 1, 2, 3, 2]));
export {};
