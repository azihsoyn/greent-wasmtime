class S { constructor(e) { this._e = e; } get e() { return this._e; } } const p = new Proxy(new S(3), { get: function (t, k) { return k in t ? t[k] : "none"; } }); console.log(p.e, p.zz);
