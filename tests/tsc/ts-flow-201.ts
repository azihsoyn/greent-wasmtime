// A template engine with filters, blocks and escaping.
type Value = string | number | boolean | null | undefined | Value[] | { [key: string]: Value };
type Token = { t: "text"; s: string } | { t: "out"; path: string[]; filters: [name: string, ...args: string[]][] } | { t: "open"; tag: "if" | "each" | "with"; path: string[]; as?: string } | { t: "else" } | { t: "close"; tag: string };
type Node = Extract<Token, { t: "text" | "out" }> | { t: "block"; tag: "if" | "each" | "with"; path: string[]; as: string; yes: Node[]; no: Node[] };
class TemplateError extends Error { override name = "TemplateError"; readonly line: number; constructor(message: string, line: number) { super(`${message} at line ${line}`); this.line = line; } }
const TAG = /\{\{\s*(?:(#)(if|each|with)\s+([\w.]+)(?:\s+as\s+(\w+))?|(\/)(\w+)|(else)|([\w.]+)((?:\s*\|\s*\w+(?::[^|}]+)*)*))\s*\}\}/g;
function* tokens(source: string): Generator<Token & { line: number }> {
  let at = 0, line = 1; const count = (s: string) => { line += s.split("\n").length - 1; };
  for (const m of source.matchAll(TAG)) {
    const text = source.slice(at, m.index); if (text) yield { t: "text", s: text, line }; count(text);
    const [all, open, tag, path, as, close, closed, other, out, filters] = m;
    if (open) yield { t: "open", tag: tag as "if" | "each" | "with", path: path.split("."), as, line };
    else if (close) yield { t: "close", tag: closed, line };
    else if (other) yield { t: "else", line };
    else yield { t: "out", path: out.split("."), filters: filters.split("|").map((f) => f.trim()).filter(Boolean).map((f) => f.split(":") as [string, ...string[]]), line };
    count(all); at = m.index! + all.length;
  }
  if (at < source.length) yield { t: "text", s: source.slice(at), line };
}
function parse(source: string): Node[] {
  const root: Node[] = []; const stack: { node: Extract<Node, { t: "block" }>; line: number; into: Node[] }[] = [];
  const into = () => stack.at(-1)?.into ?? root;
  for (const k of tokens(source)) {
    switch (k.t) {
      case "text": into().push({ t: "text", s: k.s }); break;
      case "out": into().push({ t: "out", path: k.path, filters: k.filters }); break;
      case "open": { const node = { t: "block" as const, tag: k.tag, path: k.path, as: k.as ?? "this", yes: [], no: [] } as Extract<Node, { t: "block" }>; into().push(node); stack.push({ node, line: k.line, into: node.yes }); break; }
      case "else": { const top = stack[stack.length - 1]; if (!top) throw new TemplateError("else without a block", k.line); top.into = top.node.no; break; }
      case "close": { const top = stack.pop(); if (top?.node.tag !== k.tag) throw new TemplateError(`unexpected /${k.tag}`, k.line); break; }
    }
  }
  if (stack.length) throw new TemplateError(`${stack[0].node.tag} is not closed`, stack[0].line);
  return root;
}
const filters: Record<string, (v: Value, ...args: string[]) => Value> = {
  upper: (v) => String(v).toUpperCase(), join: (v, by = ", ") => (Array.isArray(v) ? v.join(by) : v), or: (v, d) => (v === undefined || v === null || v === "" ? d : v),
  fixed: (v, n = "2") => (typeof v === "number" ? v.toFixed(+n) : v), size: (v) => (Array.isArray(v) || typeof v === "string" ? v.length : v && typeof v === "object" ? Object.keys(v).length : 0),
};
const escape = (s: string) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!);
class Scope {
  private readonly vars: { [key: string]: Value }; private readonly up?: Scope;
  constructor(vars: { [key: string]: Value }, up?: Scope) { this.vars = vars; this.up = up; }
  find([head, ...rest]: string[]): Value { let v: Value = head in this.vars ? this.vars[head] : this.up?.find([head]); for (const k of rest) v = v !== null && typeof v === "object" ? (Array.isArray(v) ? v[Number(k)] : v[k]) : undefined; return v; }
}
const truthy = (v: Value) => (Array.isArray(v) ? v.length > 0 : !!v);
function render(nodes: readonly Node[], scope: Scope): string {
  return nodes.map((n): string => {
    if (n.t === "text") return n.s;
    const v = scope.find(n.path);
    if (n.t === "out") return escape(String(n.filters.reduce<Value>((x, [name, ...args]) => { const f = filters[name]; if (!f) throw new Error(`no filter ${name}`); return f(x, ...args); }, v) ?? ""));
    if (n.tag === "each") { const items = Array.isArray(v) ? v.map((x, i): [Value, Value] => [x, i]) : Object.entries((v ?? {}) as Record<string, Value>).map(([k, x]): [Value, Value] => [x, k]); return items.length ? items.map(([x, key], i) => render(n.yes, new Scope({ [n.as]: x, key, last: i === items.length - 1 }, scope))).join("") : render(n.no, scope); }
    return truthy(v) ? render(n.yes, n.tag === "with" ? new Scope({ [n.as]: v, ...(v as { [k: string]: Value }) }, scope) : scope) : render(n.no, scope);
  }).join("");
}
const page = `<h1>{{ title | upper }}</h1>
{{#each users as user}}- {{ user.name }}{{#if user.tags}} [{{ user.tags | join:/ }}]{{else}} (none){{/if}} {{ user.score | fixed:1 | or:n/a }}{{#if last}}.{{else}};{{/if}}
{{/each}}{{#each empty}}x{{else}}nothing{{/each}} {{#with owner as o}}{{ o.name }}={{ name }} {{ title | size }}{{/with}} {{ missing | or:? }}
{{#each table as v}}{{ key }}:{{ v }} {{/each}}`;
console.log(render(parse(page), new Scope({ title: "A & B", users: [{ name: "Ann <a>", tags: ["x", "y"], score: 3.14159 }, { name: "Bob", tags: [], score: null }], empty: [], owner: { name: "\"O\"" }, table: { a: 1, b: true } })));
for (const bad of ["a\n{{/if}}", "{{#if a}}\n{{else}}", "{{else}}", "{{ x | nope }}"]) try { render(parse(bad), new Scope({})); } catch (e) { console.log(e instanceof TemplateError ? [e.name, e.line, e.message] : (e as Error).message); }
