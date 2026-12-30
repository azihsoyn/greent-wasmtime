class N { a() {} } class M extends N { extra() {} } const f = (x) => x; const p = f(M.prototype); const q = Object.getPrototypeOf(p); console.log("a" in q, "a" in p, typeof q.a, typeof p.a);
