interface Api { base: string; url(p: string): string; retry?: (n: number) => string }
const api: Api = { base: "http", url(p) { return this.base + "/" + p; } }; const dev: Api = { ...api, base: "dev" }; console.log(api.url("a"), dev.url("b"), { ...dev, base: "x" }.url("c"));
function make(seed: number) { const k = seed * 2; return { n: seed, add(d: number) { this.n += d; return this; }, get double() { return this.n * k; }, set both(v: number) { this.n = v; }, show() { return `${this.n}:${k}`; } }; }
const m = make(3); const c = { ...m, extra: "e" }; c.n = 10; m.add(1); console.log(m.show(), c.show(), c.double, c.extra, m.double);
const over = { ...m, show() { return "own" + this.n; } }; over.n = 8; console.log(over.show(), m.show()); const plain = { f: (x: number) => x + 1, tag: "t" }; const p2 = { ...plain, tag: "u" }; console.log(p2.f(1), p2.tag);
const part = (o: Partial<Api>): Api => ({ base: "d", url(p) { return "def" + this.base + p; }, ...o }); console.log(part({ base: "q" }).url("1"), part({ base: "r", url(p) { return "own" + this.base + p; } }).url("2"));
