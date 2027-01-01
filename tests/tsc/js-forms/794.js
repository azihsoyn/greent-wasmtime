function f(n) { let t = {}, r = (o) => { let i = n[o]; return i == null ? o : r(i); }; return r("a"); } console.log(f({ a: "b" }));
