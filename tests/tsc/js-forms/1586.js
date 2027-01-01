const o = { s: String, a: Array }; const k = "indexOf", p = "prototype"; let v = o.s; console.log(p in v); v = v[p]; console.log(k in v, typeof v[k], v[k] === String.prototype.indexOf);
