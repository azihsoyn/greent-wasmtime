class S { constructor(e) { this._e = e; } get e() { return this._e; } } const p = new Proxy(new S(3), { get(t, k) { return t[k]; } }); console.log(p.e, p.zz);
