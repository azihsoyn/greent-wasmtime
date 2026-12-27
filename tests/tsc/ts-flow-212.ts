// A markdown to HTML converter with a plugin table and a table of contents.
type Inline = string | { tag: "b" | "i" | "code"; kids: Inline[] } | { tag: "a"; href: string; kids: Inline[] };
type Block = { kind: "h"; level: number; text: Inline[]; id: string } | { kind: "p"; text: Inline[] } | { kind: "list"; ordered: boolean; items: Block[][] } | { kind: "code"; lang?: string; lines: string[] } | { kind: "table"; head: Inline[][]; align: ("left" | "right" | null)[]; rows: Inline[][][] } | { kind: "hr" };
const esc = (s: string) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!);
const slugs = new Map<string, number>(); const slug = (s: string) => { const base = s.toLowerCase().replace(/[^\w]+/g, "-").replace(/^-|-$/g, ""); const n = slugs.get(base) ?? 0; slugs.set(base, n + 1); return n ? `${base}-${n}` : base; };
function inline(s: string): Inline[] {
  const out: Inline[] = []; const re = /`([^`]+)`|\*\*(.+?)\*\*|\*(.+?)\*|\[([^\]]+)\]\(([^)\s]+)\)/g; let last = 0;
  for (const m of s.matchAll(re)) { if (m.index > last) out.push(s.slice(last, m.index)); last = m.index + m[0].length; const [, code, bold, em, label, href] = m; if (code !== undefined) out.push({ tag: "code", kids: [code] }); else if (bold !== undefined) out.push({ tag: "b", kids: inline(bold) }); else if (em !== undefined) out.push({ tag: "i", kids: inline(em) }); else out.push({ tag: "a", href, kids: inline(label) }); }
  if (last < s.length) out.push(s.slice(last)); return out;
}
const plain = (k: Inline[]): string => k.map((x) => (typeof x === "string" ? x : plain(x.kids))).join("");
class Reader { #at = 0; readonly #lines: string[]; constructor(lines: string[]) { this.#lines = lines; } get done() { return this.#at >= this.#lines.length; } peek(n = 0): string | undefined { return this.#lines[this.#at + n]; } next() { return this.#lines[this.#at++]!; } *while(f: (l: string) => boolean) { while (!this.done && f(this.peek()!)) yield this.next(); } }
type Rule = (r: Reader) => Block | null;
const rules: Record<string, Rule> = {
  heading: (r) => { const m = /^(#{1,6})\s+(.*?)\s*#*$/.exec(r.peek()!); if (!m) return null; r.next(); const text = inline(m[2]); return { kind: "h", level: m[1].length, text, id: slug(plain(text)) }; },
  fence: (r) => { const m = /^```(\w+)?/.exec(r.peek()!); if (!m) return null; r.next(); const lines = [...r.while((l) => !l.startsWith("```"))]; if (!r.done) r.next(); return { kind: "code", lang: m[1], lines }; },
  hr: (r) => (/^(-{3,}|\*{3,})$/.test(r.peek()!) ? (r.next(), { kind: "hr" }) : null),
  table: (r) => { const cells = (l: string) => l.replace(/^\||\|$/g, "").split("|").map((c) => c.trim()); const sep = r.peek(1); if (!r.peek()!.includes("|") || !sep || !/^[|:\-\s]+$/.test(sep)) return null; const head = cells(r.next()).map(inline); const align = cells(r.next()).map((c) => (c.endsWith(":") ? "right" : c.startsWith(":") ? "left" : null)); return { kind: "table", head, align, rows: [...r.while((l) => l.includes("|"))].map((l) => cells(l).map(inline)) }; },
  list: (r) => { const m = /^(?:[-*]|(\d+)\.)\s/.exec(r.peek()!); if (!m) return null; const items: Block[][] = []; while (!r.done && /^(?:[-*]|\d+\.)\s/.test(r.peek()!)) { const first = r.next().replace(/^(?:[-*]|\d+\.)\s+/, ""); const rest = [...r.while((l) => /^\s{2,}\S/.test(l))].map((l) => l.replace(/^\s{2,3}/, "")); items.push(parse([first, ...rest])); } return { kind: "list", ordered: m[1] !== undefined, items }; },
};
function parse(lines: string[]): Block[] { const r = new Reader(lines), out: Block[] = []; outer: while (!r.done) { if (!r.peek()!.trim()) { r.next(); continue; } for (const k in rules) { const b = rules[k](r); if (b) { out.push(b); continue outer; } } const p = [r.next()]; p.push(...r.while((l) => l.trim() !== "" && !/^(#|```|[-*]\s|\d+\.\s)/.test(l))); out.push({ kind: "p", text: inline(p.join(" ")) }); } return out; }
const html = (k: Inline[]): string => k.map((x) => { if (typeof x === "string") return esc(x); const body = html(x.kids); return x.tag === "a" ? `<a href="${esc(x.href)}">${body}</a>` : `<${x.tag}>${body}</${x.tag}>`; }).join("");
const render: { [K in Block["kind"]]: (b: Extract<Block, { kind: K }>) => string } = {
  h: ({ level, id, text }) => `<h${level} id="${id}">${html(text)}</h${level}>`, p: (b) => `<p>${html(b.text)}</p>`, hr: () => "<hr>", code: ({ lang, lines }) => `<pre><code${lang ? ` class="${lang}"` : ""}>${lines.map(esc).join("\n")}</code></pre>`,
  list: ({ ordered, items }) => { const t = ordered ? "ol" : "ul"; return `<${t}>${items.map((i) => `<li>${i.length === 1 && i[0].kind === "p" ? html(i[0].text) : show(i)}</li>`).join("")}</${t}>`; },
  table: ({ head, align, rows }) => { const row = (cs: Inline[][], t: "th" | "td") => `<tr>${cs.map((c, i) => `<${t}${align[i] ? ` align=${align[i]}` : ""}>${html(c)}</${t}>`).join("")}</tr>`; return `<table>${row(head, "th")}${rows.map((r) => row(r, "td")).join("")}</table>`; },
};
const show = (bs: Block[]): string => bs.map((b) => (render[b.kind] as (b: Block) => string)(b)).join("\n");
type Toc = { id: string; title: string; kids: Toc[] }; const toc = (bs: Block[]) => { const root: Toc = { id: "", title: "", kids: [] }; const stack: [number, Toc][] = [[0, root]]; for (const b of bs) if (b.kind === "h") { while (stack.at(-1)![0] >= b.level) stack.pop(); const t: Toc = { id: b.id, title: plain(b.text), kids: [] }; stack.at(-1)![1].kids.push(t); stack.push([b.level, t]); } return root.kids; };
const doc = parse(`# Guide to *greent*\n\nSome **bold and *nested*** text with \`a < b\`\nand a [link](https://x.org/?a=1&b=2).\n\n## Use\n\n1. one\n2. two\n   - deep\n   - \`er\`\n\n## Use\n---\n\`\`\`ts\nconst x = "<b>";\n\`\`\`\n\n| n | v |\n|:--|--:|\n| a | 1 |\n| **b** | 2 |\n\n### End`.split("\n"));
console.log(show(doc)); console.log(JSON.stringify(toc(doc))); console.log(doc.map((b) => b.kind).join(), doc[0], doc.find((b) => b.kind === "table")?.align);
