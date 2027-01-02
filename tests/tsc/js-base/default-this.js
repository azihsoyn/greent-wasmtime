class C { constructor(l) { this.l = l; } }
class P { constructor(a, b) { this.a = a; } resolve(v, o) { return [v, o]; } }
class F { value = { k: 1 }; resolve(path, options, more = true, context = new C(options)) { const p = new P(this, path, context); try { const r = p.resolve(this.value, options); return r; } catch (e) { if (!options) throw e; return 1; } } }
const f = new F(); console.log(f.resolve("x"));
