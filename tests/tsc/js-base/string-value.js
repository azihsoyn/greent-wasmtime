const fs = [String, Number, Boolean, Array, Object, BigInt, Symbol]; for (const f of fs) { try { console.log(f.name, [f()], [f(undefined)]); } catch (e) { console.log(f.name, e.message); } }
const o = { s: String, n: Number }; console.log([o.s()], [o.n()], [o.s(undefined)], [o.n(undefined)]); const g = (F) => F(); console.log([g(String)], [g(Number)], [["a", 1].map(String)]);
