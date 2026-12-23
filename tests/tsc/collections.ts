class M extends Map<string, number> { inc(k: string): this { this.set(k, (this.get(k) ?? 0) + 1); return this; } }
const m = new M(); m.inc("a").inc("a").inc("b"); console.log(m.get("a"), m.size, m instanceof Map, m);
class Tags extends Set<string> { table: number = 1; addAll(...xs: string[]): this { for (const x of xs) this.add(x); return this; } }
const tags = new Tags(); tags.addAll("x", "y", "x"); console.log(tags, tags.table, [...tags], Object.keys(new Map([[1, 2]])), JSON.stringify(new Set([1])));
