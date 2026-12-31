class S { constructor(e) { this._e = e; } get e() { return this._e; } m() { return this._e + 1; } } const p = new Proxy(new S(3), {}); console.log(p.e, p._e, p.m());
