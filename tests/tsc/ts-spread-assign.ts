const base = { n: 1, inc() { this.n++; return this.n; } };
const a = Object.assign({}, base); a.n = 10; console.log(a.inc(), base.n);
const b = Object.assign({ tag: "t" }, base, { n: 5 }); console.log(b.inc(), b.tag, base.n);
const c = structuredClone({ n: base.n }); console.log(c.n);
