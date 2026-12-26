const counter = { n: 0, inc() { this.n += 1; return this; }, add(d: number, times = 1) { for (let i = 0; i < times; i++) this.n += d; return this; }, get value() { return this.n; } };
console.log(counter.inc().inc().add(3).add(1, 2).value, counter.n, counter.inc() === counter);
function query(table: string) { const parts: string[] = []; return { limitTo: -1, where(c: string) { parts.push(c); return this; }, limit(n: number) { this.limitTo = n; return this; }, build() { return `select * from ${table}` + (parts.length ? " where " + parts.join(" and ") : "") + (this.limitTo >= 0 ? ` limit ${this.limitTo}` : ""); } }; }
console.log(query("t").where("a=1").where("b=2").limit(5).build()); console.log(query("u").build()); const q = query("v").limit(1); console.log(q.where("x").build(), q.build());
const copy = { ...counter, n: 100 }; console.log(copy.inc().inc().value, counter.n);
