// Text tools: a Markdown renderer, a template language, a line diff (Myers), a glob matcher and a YAML-like reader, checked over many documents on several threads.
import { go } from "greent:threads";
import { createHash } from "node:crypto";

// ---- Markdown
type Wrap<K extends string> = K extends string ? { type: K; children: Inline[] } : never;
type Inline = { type: "text"; value: string } | Wrap<"strong" | "em" | "del"> | { type: "code"; value: string } | { type: "link"; href: string; title?: string; children: Inline[] };
type Align = "left" | "right" | "center" | undefined;
type Block =
  | { type: "heading"; depth: 1 | 2 | 3 | 4 | 5 | 6; children: Inline[]; id: string }
  | { type: "paragraph"; children: Inline[] }
  | { type: "code"; lang?: string; lines: string[] }
  | { type: "list"; ordered: boolean; start: number; items: Block[][]; tasks: (boolean | undefined)[] }
  | { type: "quote"; children: Block[] }
  | { type: "table"; align: Align[]; head: Inline[][]; rows: Inline[][][] }
  | { type: "rule" };

const escapeHtml = (s: string) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!);
const INLINE: [RegExp, (m: RegExpMatchArray) => Inline][] = [
  [/^`([^`]+)`/, ([, value]) => ({ type: "code", value: value! })],
  [/^\*\*(.+?)\*\*/, (m) => ({ type: "strong", children: inline(m[1]!) })],
  [/^[*_](.+?)[*_]/, (m) => ({ type: "em", children: inline(m[1]!) })],
  [/^~~(.+?)~~/, (m) => ({ type: "del", children: inline(m[1]!) })],
  [/^\[([^\]]*)\]\((\S+?)(?:\s+"([^"]*)")?\)/, ([, text, href, title]) => ({ type: "link", href: href!, children: inline(text!), ...(title !== undefined && { title }) })],
];
function inline(src: string): Inline[] {
  const out: Inline[] = [];
  let plain = "";
  const flush = () => { if (plain) out.push({ type: "text", value: plain }); plain = ""; };
  outer: while (src) {
    if (src[0] === "\\" && src.length > 1) { plain += src[1]; src = src.slice(2); continue; }
    for (const [re, make] of INLINE) {
      const m = src.match(re);
      if (m) { flush(); out.push(make(m)); src = src.slice(m[0].length); continue outer; }
    }
    plain += src[0];
    src = src.slice(1);
  }
  flush();
  return out;
}
const plainText = (all: readonly Inline[]): string => all.map((n) => ("value" in n ? n.value : plainText(n.children))).join("");
const cells = (row: string) => row.trim().replace(/^\||\|$/g, "").split("|").map((c) => c.trim());

function blocks(lines: string[], ids = new Map<string, number>()): Block[] {
  const out: Block[] = [];
  let i = 0;
  const take = (ok: (l: string) => boolean) => { const from = i; while (i < lines.length && ok(lines[i]!)) i++; return lines.slice(from, i); };
  while (i < lines.length) {
    const line = lines[i]!;
    let m: RegExpExecArray | null;
    if (!line.trim()) { i++; }
    else if ((m = /^(#{1,6})\s+(.*?)\s*#*$/.exec(line))) {
      const children = inline(m[2]!), base = plainText(children).toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "-").replace(/^-|-$/g, "");
      const seen = ids.get(base) ?? 0;
      ids.set(base, seen + 1);
      out.push({ type: "heading", depth: m[1]!.length as 1 | 2 | 3 | 4 | 5 | 6, children, id: seen ? `${base}-${seen}` : base });
      i++;
    } else if ((m = /^```(\w*)/.exec(line))) {
      i++;
      const body = take((l) => !l.startsWith("```"));
      i++;
      out.push({ type: "code", lines: body, ...(m[1] ? { lang: m[1] } : {}) });
    } else if (/^(\*\s*){3,}$|^-{3,}$/.test(line)) { out.push({ type: "rule" }); i++; }
    else if (line.startsWith(">")) out.push({ type: "quote", children: blocks(take((l) => l.startsWith(">")).map((l) => l.replace(/^>\s?/, "")), ids) });
    else if ((m = /^(?:[-*+]|(\d+)\.)\s/.exec(line))) {
      const ordered = m[1] !== undefined, items: string[][] = [];
      for (const l of take((l) => /^(?:[-*+]|\d+\.)\s|^\s{2,}\S/.test(l))) {
        const own = /^(?:[-*+]|\d+\.)\s+(.*)$/.exec(l);
        if (own) items.push([own[1]!]); else items.at(-1)!.push(l.replace(/^\s{2,3}/, ""));
      }
      const tasks = items.map((it) => { const t = /^\[([ x])\]\s+/.exec(it[0]!); if (t) it[0] = it[0]!.slice(t[0].length); return t ? t[1] === "x" : undefined; });
      out.push({ type: "list", ordered, start: Number(m[1] ?? 1), items: items.map((it) => blocks(it, ids)), tasks });
    } else if (line.includes("|") && /^\s*\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$/.test(lines[i + 1] ?? "")) {
      const [head, marks, ...rows] = take((l) => l.includes("|"));
      const align = cells(marks!).map((c): Align => (c.startsWith(":") && c.endsWith(":") ? "center" : c.endsWith(":") ? "right" : c.startsWith(":") ? "left" : undefined));
      out.push({ type: "table", align, head: cells(head!).map(inline), rows: rows.map((r) => cells(r).map((c) => inline(c))) });
    } else out.push({ type: "paragraph", children: inline(take((l) => !!l.trim() && !/^(#|>|```|[-*+]\s|\d+\.\s)/.test(l)).join(" ")) });
  }
  return out;
}

type Renderers<U extends { type: string }, R> = { [K in U["type"]]: (node: Extract<U, { type: K }>) => R };
const visit = <U extends { type: string }, R>(on: Renderers<U, R>) => (node: U): R => (on[node.type as U["type"]] as (n: U) => R)(node);
const tag = (name: string, body: string, attrs: Record<string, string | undefined> = {}) =>
  `<${name}${Object.entries(attrs).flatMap(([k, v]) => (v === undefined ? [] : [` ${k}="${escapeHtml(v)}"`])).join("")}>${body}</${name}>`;
const inlineHtml: (n: Inline) => string = visit<Inline, string>({
  text: (n) => escapeHtml(n.value),
  code: (n) => tag("code", escapeHtml(n.value)),
  strong: (n) => tag("strong", n.children.map(inlineHtml).join("")),
  em: (n) => tag("em", n.children.map(inlineHtml).join("")),
  del: ({ children }) => tag("del", children.map(inlineHtml).join("")),
  link: ({ href, title, children }) => tag("a", children.map(inlineHtml).join(""), { href, title }),
});
const all = (nodes: readonly Inline[]) => nodes.map(inlineHtml).join("");
const blockHtml: (b: Block) => string = visit<Block, string>({
  heading: (h) => tag(`h${h.depth}`, all(h.children), { id: h.id }),
  paragraph: (p) => tag("p", all(p.children)),
  code: ({ lang, lines }) => tag("pre", tag("code", escapeHtml(lines.join("\n")), { class: lang && `language-${lang}` })),
  quote: (q) => tag("blockquote", q.children.map(blockHtml).join("")),
  rule: () => "<hr>",
  list: ({ ordered, start, items, tasks }) => tag(ordered ? "ol" : "ul", items.map((it, i) => {
    const [first, ...rest] = it, body = first?.type === "paragraph" ? all(first.children) : first ? blockHtml(first) : "";
    const box = tasks[i] === undefined ? "" : `<input type="checkbox"${tasks[i] ? " checked" : ""}> `;
    return tag("li", box + body + rest.map(blockHtml).join(""));
  }).join(""), { start: ordered && start !== 1 ? String(start) : undefined }),
  table: ({ align, head, rows }) => {
    const row = (name: "th" | "td") => (r: Inline[][]) => tag("tr", r.map((c, i) => tag(name, all(c), { align: align[i] })).join(""));
    return tag("table", tag("thead", row("th")(head)) + tag("tbody", rows.map(row("td")).join("")));
  },
});
const markdown = (src: string) => blocks(src.split(/\r?\n/)).map(blockHtml).join("\n");

// ---- Templates: {{ a.b | upper }}, {{#each xs as x}}...{{/each}}, {{#if a}}...{{else}}...{{/if}}
type Value = string | number | boolean | null | undefined | Value[] | { [key: string]: Value };
type Scope = { readonly vars: Record<string, Value>; readonly parent?: Scope };
type Part = (s: Scope) => string;
const FILTERS: Record<string, (v: Value, ...args: string[]) => Value> = {
  upper: (v) => String(v).toUpperCase(),
  join: (v, sep = ",") => (Array.isArray(v) ? v.map(String).join(sep) : v),
  fixed: (v, n = "2") => (typeof v === "number" ? v.toFixed(+n) : v),
  size: (v) => (Array.isArray(v) || typeof v === "string" ? v.length : v && typeof v === "object" ? Object.keys(v).length : 0),
  default: (v, other) => v ?? other,
};
const lookup = (path: string, scope: Scope | undefined): Value => {
  const [head, ...rest] = path.split(".");
  for (; scope; scope = scope.parent) if (Object.hasOwn(scope.vars, head!)) return rest.reduce<Value>((v, k) => (Array.isArray(v) ? v[Number(k)] : v && typeof v === "object" ? v[k] : undefined), scope.vars[head!]);
  return undefined;
};
const expression = (src: string) => {
  const [path, ...filters] = src.split("|").map((s) => s.trim());
  const steps = filters.map((f) => { const [name, ...args] = f.split(":"); const fn = FILTERS[name!]; if (!fn) throw new RangeError(`no filter ${name}`); return (v: Value) => fn(v, ...args); });
  return (s: Scope): Value => steps.reduce((v, f) => f(v), lookup(path!, s));
};
const truthy = (v: Value) => (Array.isArray(v) ? v.length > 0 : !!v);
function template(src: string): (vars: Record<string, Value>) => string {
  const tokens = src.split(/(\{\{.*?\}\})/s);
  let at = 0;
  const parse = (until: string[]): { parts: Part[]; end?: string } => {
    const parts: Part[] = [];
    while (at < tokens.length) {
      const t = tokens[at++]!;
      if (!t.startsWith("{{")) { if (t) parts.push(() => t); continue; }
      const code = t.slice(2, -2).trim();
      if (until.includes(code)) return { parts, end: code };
      if (code.startsWith("#each ")) {
        const [, list, name] = /^#each (.+) as (\w+)$/.exec(code) ?? [], of = expression(list!), { parts: body } = parse(["/each"]);
        parts.push((s) => { const v = of(s); return Array.isArray(v) ? v.map((x, i) => body.map((p) => p({ vars: { [name!]: x, index: i, last: i === v.length - 1 }, parent: s })).join("")).join("") : ""; });
      } else if (code.startsWith("#if ")) {
        const test = expression(code.slice(4)), yes = parse(["else", "/if"]), no = yes.end === "else" ? parse(["/if"]).parts : [];
        parts.push((s) => (truthy(test(s)) ? yes.parts : no).map((p) => p(s)).join(""));
      } else { const e = expression(code); parts.push((s) => { const v = e(s); return v === undefined || v === null ? "" : escapeHtml(typeof v === "object" ? JSON.stringify(v) : `${v}`); }); }
    }
    if (until.length) throw new SyntaxError(`missing ${until.join(" or ")}`);
    return { parts };
  };
  const { parts } = parse([]);
  return (vars) => parts.map((p) => p({ vars })).join("");
}

// ---- Myers' diff
type Edit = readonly [op: " " | "+" | "-", line: string];
function diff(a: readonly string[], b: readonly string[]): Edit[] {
  const max = a.length + b.length, trace: Int32Array[] = [], v = new Int32Array(2 * max + 2);
  search: for (let d = 0; d <= max; d++) {
    trace.push(v.slice());
    for (let k = -d; k <= d; k += 2) {
      let x = k === -d || (k !== d && v[max + k - 1]! < v[max + k + 1]!) ? v[max + k + 1]! : v[max + k - 1]! + 1;
      while (x < a.length && x - k < b.length && a[x] === b[x - k]) x++;
      v[max + k] = x;
      if (x >= a.length && x - k >= b.length) break search;
    }
  }
  const out: Edit[] = [];
  for (let d = trace.length - 1, x = a.length, y = b.length; d >= 0; d--) {
    const was = trace[d]!, k = x - y, down = k === -d || (k !== d && was[max + k - 1]! < was[max + k + 1]!);
    const px = d ? was[max + (down ? k + 1 : k - 1)]! : 0, py = d ? px - (down ? k + 1 : k - 1) : 0;
    while (x > px && y > py) { out.push([" ", a[--x]!]); y--; }
    if (d) out.push(down ? ["+", b[--y]!] : ["-", a[--x]!]);
  }
  return out.reverse();
}

// ---- Globs and a small YAML
const glob = (pattern: string): RegExp => new RegExp("^" + pattern.replace(/\*\*\/|\*\*|\*|\?|\{([^}]*)\}|[.+^$()|[\]\\]/g, (m, alt?: string) => alt !== undefined ? `(?:${alt.split(",").join("|")})` : ({ "**/": "(?:.*/)?", "**": ".*", "*": "[^/]*", "?": "[^/]" })[m] ?? `\\${m}`) + "$");
function yaml(src: string): Value {
  const lines = src.split("\n").filter((l) => l.trim() && !l.trim().startsWith("#")).map((l) => ({ depth: l.search(/\S/), text: l.trim() }));
  let i = 0;
  const scalar = (s: string): Value => (/^-?\d+(\.\d+)?$/.test(s) ? +s : s === "true" || s === "false" ? s === "true" : s === "~" ? null : /^\[.*\]$/.test(s) ? s.slice(1, -1).split(",").map((x) => scalar(x.trim())) : s.replace(/^(['"])(.*)\1$/, "$2"));
  const block = (depth: number): Value => {
    if (lines[i]?.text.startsWith("- ")) {
      const list: Value[] = [];
      while (i < lines.length && lines[i]!.depth === depth && lines[i]!.text.startsWith("- ")) {
        const line = lines[i]!, rest = line.text.slice(2);
        if (/^\w+:(\s|$)/.test(rest)) { lines[i] = { depth: depth + 2, text: rest }; list.push(block(depth + 2)); } else { list.push(scalar(rest)); i++; }
      }
      return list;
    }
    const map: { [key: string]: Value } = {};
    while (i < lines.length && lines[i]!.depth === depth) {
      const [, key, value] = /^([\w.-]+):\s*(.*)$/.exec(lines[i++]!.text)!;
      map[key!] = value ? scalar(value) : i < lines.length && lines[i]!.depth > depth ? block(lines[i]!.depth) : null;
    }
    return map;
  };
  return block(0);
}

const DOC = `# Hello *World*\n\nSome **bold _text_** and \`code <b>\`, [a link](https://e.org/?a=1&b=2 "T").\nMore \\*text\\*.\n\n## List\n\n- one\n- [x] two\n  - nested\n- [ ] ~~three~~\n\n3. c\n4. d\n\n> quote\n> # List\n\n| a | b | c |\n|---|:-:|--:|\n| 1 | **2** | 3 |\n\n\`\`\`ts\nconst x = a < b;\n\`\`\`\n---\n`;
console.log(markdown(DOC));
const page = template(`<h1>{{ title | upper }}</h1>{{#each users as u}}{{#if u.admin}}*{{else}}-{{/if}}{{ u.name }} {{ u.tags | join:/ | default:none }} {{ u.score | fixed:1 }}{{#if last}}.{{else}}, {{/if}}{{/each}} {{ users | size }} {{ meta }} {{ nope }}`);
const DATA: Record<string, Value> = { title: "a & b", users: [{ name: "<Ann>", admin: true, tags: ["x", "y"], score: 1.25 }, { name: "Bob", score: 3 }], meta: { a: [1, null] } };
console.log(page(DATA));
for (const bad of ["{{#if a}}x", "{{ a | nope }}"]) try { template(bad)({}); } catch (e) { console.log((e as Error).name, (e as Error).message, e instanceof SyntaxError); }
const [before, after] = ["a b c a b b a", "c b a b a c"].map((s) => s.split(" ")) as [string[], string[]];
console.log(diff(before, after).map((e) => e.join("")).join(" "), diff([], ["x"]), diff(["x"], []));
console.log(["src/a.ts", "src/x/b.tsx", "a.js", "src/x.d.ts"].map((f) => [glob("src/**/*.{ts,tsx}").test(f), glob("?.js").test(f)]));
console.dir(yaml("name: demo\nversion: 1.5\n# note\ntags: [a, 'b', 3]\ndeps:\n  - id: x\n    on: true\n  - id: y\n    opts:\n      deep: ~\nempty:\nlast: \"q: r\"\n"), { depth: null });

const digest = (s: string) => createHash("sha256").update(s).digest("hex").slice(0, 12);
const jobs = Array.from({ length: 6 }, (_, w) => go(() => {
  let sum = "";
  for (let i = 0; i < 30; i++) {
    const doc = DOC.replace("World", `World ${w} ${i}`) + "\n- z\n".repeat(i % 5), html = markdown(doc);
    const d = diff(DOC.split("\n"), doc.split("\n"));
    sum = digest(sum + html + d.map(([op, l]) => op + l).join("\n") + page({ ...DATA, title: `t${i}` }));
  }
  return sum;
}));
console.log(await Promise.all(jobs));
