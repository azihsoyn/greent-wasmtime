class M extends Map { extra() {} } const p = M.prototype; const g = (p) => [typeof p.get, typeof p.extra, "get" in p, "extra" in p, p.hasOwnProperty("get")]; console.log(g(M.prototype));
