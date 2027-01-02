class P { resolve(v) { return v; } }
class F { value = 3; resolve(path) { const p = new P(); return p.resolve(this.value); } }
class R { fs = {}; add() { const f = new F(); this.fs.x = f; return f; } go(...a) { const r = this.fs.x; return r.resolve(...a); } go2(a, b) { const r = this.fs.x; return r.resolve(a, b); } get(p) { return this.go2(p, "")?.value; } }
const r = new R(); r.add(); console.log(r.go("x"), r.go2("x"), r.get("x"));
