const m = new Map(); m.foo = 1; console.log(m.foo, "foo" in m, m.bar); const p = Promise.resolve(3); p.cancel = () => "c"; console.log(p.cancel(), p.foo); const d = new Date(0); d.tag = "t"; d.tag += "u"; console.log(d.tag, d.nope);
const r = /x/; r.k = 2; r.k++; console.log(r.k, r); function* g() { yield 1; } const it = g(); it.then = (f) => f(9); it.__q = true; console.log(it.__q, typeof it.then, [...it]); it.then(console.log);
const u = new Uint8Array(2); u.foo = 3; console.log(u.foo, u); delete m.foo; console.log(m.foo, m); Object.assign(p, { a: 1, b: 2 }); console.log(p.a + p.b); const s = new Set([1]); s["x y"] = 4; console.log(s["x y"], s);
const e = new Error("m"); e.code = "E"; console.log(e.code); const q = Object.assign(new Map(), { z: 1 }); console.log(q.z, q.size);
