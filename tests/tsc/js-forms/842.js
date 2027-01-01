class S { constructor(e) { this._e = e; } get e() { return this._e; } m() { return 7; } } const p = new Proxy(new S(3), { get(t, k) { return Reflect.get(t, k); } }); console.log(p.e, p._e, p.m());
