// Scripts written with almost no types: a CSV report, a tiny template engine and an LRU cache.
const csv = `date,region,item,qty,price
2024-01-03,north,apple,10,0.5
2024-01-04,south,pear,4,0.75
2024-01-04,north,apple,6,0.5
2024-02-01,east,fig,20,0.2
2024-02-02,south,apple,1,0.55`;
function parse(text) {
  const [head, ...lines] = text.split("\n");
  const names = head.split(",");
  return lines.map(line => {
    const row = {};
    line.split(",").forEach((v, i) => { row[names[i]] = isNaN(Number(v)) ? v : Number(v); });
    return row;
  });
}
const groupBy = (rows, key) => { const out = {}; for (const r of rows) (out[key(r)] ??= []).push(r); return out; };
const sum = (rows, f) => rows.reduce((t, r) => t + f(r), 0);
const rows = parse(csv);
const report = {};
for (const [region, rs] of Object.entries(groupBy(rows, r => r.region))) report[region] = { n: rs.length, total: Number(sum(rs, r => r.qty * r.price).toFixed(2)) };
console.log(report);
let top = null;
for (const name in report) if (!top || report[name].total > top.total) top = { name, ...report[name] };
console.log("top:", top.name, top.total);
const months = {}; for (const r of rows) { const m = r.date.slice(0, 7); months[m] = (months[m] || 0) + r.qty; } console.log(months);
function compile(src) {
  const parts = [], re = /\{\{(#each|#if|\/each|\/if)?\s*([\w.]*)\s*\}\}/g;
  let last = 0, m = null;
  while ((m = re.exec(src))) { if (m.index > last) parts.push({ op: "text", arg: src.slice(last, m.index) }); parts.push({ op: m[1] ?? "value", arg: m[2] }); last = re.lastIndex; }
  parts.push({ op: "text", arg: src.slice(last) });
  const get = (ctx, path) => path === "this" || path === "" ? ctx : path.split(".").reduce((o, k) => (o == null ? o : o[k]), ctx);
  const run = (ctx, i, stop) => {
    let out = "";
    while (i < parts.length && parts[i].op !== stop) {
      const p = parts[i++];
      if (p.op === "text") out += p.arg;
      else if (p.op === "value") out += get(ctx, p.arg) ?? "";
      else {
        const end = p.op === "#each" ? "/each" : "/if", v = get(ctx, p.arg), items = p.op === "#each" ? v ?? [] : v ? [ctx] : [];
        let next = run(items.length ? items[0] : {}, i, end);
        for (const [n, item] of items.entries()) { if (n) next = run(item, i, end); out += next[0]; }
        i = next[1] + 1;
      }
    }
    return [out, i];
  };
  return ctx => run(ctx, 0, null)[0];
}
const page = compile("<h1>{{title}}</h1>{{#if show}}<ul>{{#each items}}<li>{{name}}: {{tags.length}}</li>{{/each}}</ul>{{/if}}{{#each names}}{{this}};{{/each}}!");
console.log(page({ title: "T", show: true, items: [{ name: "a", tags: [1, 2] }, { name: "b", tags: [] }], names: ["x", "y"] })); console.log(page({ title: "U", show: false, names: [] }));
class LRU {
  map = new Map(); max; hits = 0;
  constructor(max) { this.max = max; }
  get(k) { if (!this.map.has(k)) return undefined; const v = this.map.get(k); this.map.delete(k); this.map.set(k, v); this.hits++; return v; }
  set(k, v) { this.map.delete(k); this.map.set(k, v); if (this.map.size > this.max) this.map.delete(this.map.keys().next().value); return this; }
}
const c = new LRU(2).set("a", 1).set("b", [2]); c.get("a"); c.set("c", { z: 3 }); console.log(c.get("b"), c.get("a"), c.get("c").z, c.hits, [...c.map.keys()]);
function deepEqual(a, b) { if (a === b) return true; if (typeof a !== "object" || typeof b !== "object" || a === null || b === null) return false; const ka = Object.keys(a), kb = Object.keys(b); return ka.length === kb.length && ka.every(k => deepEqual(a[k], b[k])); }
console.log(deepEqual({ a: [1, { b: 2 }] }, { a: [1, { b: 2 }] }), deepEqual([1], [2]), deepEqual(null, {}));
export {};
