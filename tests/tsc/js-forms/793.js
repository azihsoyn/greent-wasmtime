function f(n) { let t = {}, r = (o) => { let i = n[o]; return i == null ? (t[o] = i, i) : i in t ? t[i] : r(i); }; return r("a"); } console.log(f({ a: "b" }));
