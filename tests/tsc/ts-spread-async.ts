const base = { n: 1, async load(k: number) { await null; return this.n + k; }, each(xs: number[]) { return xs.map((x) => x * this.n); }, *ids() { yield this.n; yield this.n + 1; } };
const c = { ...base, n: 7 }; (async () => { console.log(await c.load(1), await base.load(1), c.each([1, 2]), [...c.ids()], [...base.ids()]); })();
