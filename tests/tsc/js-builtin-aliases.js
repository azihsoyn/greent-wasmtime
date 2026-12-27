// Classes and functions of the language with other names, and their members.
{ const O = Object; console.log(O.keys({ a: 1 }), O.entries({ b: 2 }), O.assign({}, { c: 3 }), O.freeze([1]).length); }
{ const A = Array; console.log(A.isArray([]), A.from("ab"), A.of(1, 2), new A(3).length); }
{ const { keys, values, assign } = Object; console.log(keys({ a: 1 }), values({ a: 2 }), assign({ x: 1 }, { y: 2 })); }
{ const { isArray, from } = Array; console.log(isArray([]), isArray({}), from([1, 2], (x) => x * 2)); }
{ const root = globalThis; console.log(root.Array.isArray([1]), root.Object.keys({ a: 1 }), new root.Map([[1, 2]]).get(1)); }
{ const N = Number, S = String; console.log(N.isInteger(3), N("4") + 1, S(5) + "x", S.fromCharCode(65), N.MAX_SAFE_INTEGER, N.EPSILON > 0); }
{ const D = Date; console.log(typeof D.now(), new D(0).toISOString(), D.UTC(1970, 0, 2)); const P = Promise; P.resolve(3).then((x) => console.log("p", x)); new P((r) => r(4)).then(console.log); P.all([1, P.resolve(2)]).then(console.log); }
{ const has = Object.prototype.hasOwnProperty; const { hasOwnProperty: h2, toString: ts } = Object.prototype; console.log(has.call({ a: 1 }, "a"), h2.call({}, "a"), ts.call([])); }
{ const libs = { O: Object, A: Array, J: JSON }; console.log(libs.O.keys({ z: 1 }), libs.A.isArray(1), libs.J.stringify([1])); const pick = (C) => C.name; console.log([Array, Object, Map].map(pick)); }
{ class Store { static keys(o) { return "own " + o; } static map(f) { return f(1); } } const cs = { Store, Map }; console.log(cs.Store.keys(1), cs.Store.map((x) => x + 1), new cs.Map([[1, 2]]).size); const f = (C, x) => C.keys(x); console.log(f(Store, 2), f(Object, { q: 1 }), [...f({ keys: (x) => [x] }, 3)]); }
{ const { hasOwn, entries: es } = Object; console.log(hasOwn({ a: 1 }, "a"), es({ a: 1 }), ["1", "2"].map(Number), [65, 66].map((c) => String.fromCodePoint(c))); }
{ let O2 = Object; O2 = { keys: () => "changed" }; console.log(O2.keys()); { const K = Map; const m = new K(); m.set(1, 2); console.log(m instanceof K, m instanceof Map, K.name); } }
{ const { now } = Date, { resolve, all } = Promise; console.log(typeof now(), typeof all); const { log } = console; log("logged", [1]); const { PI, sin, max } = Math; log(PI, sin(0), max(1, 2)); const { stringify: js } = JSON; log(js([1])); }
{ const o = { keys: () => "k", map: (f) => f(1), push(x) { return "p" + x; }, join: null, slice: function (a) { return [a, this.n]; }, n: 5 }; const f = (x) => [x.keys(), x.map((v) => v + 1), x.push(3), x.slice(2)]; console.log(f(o)); const g = (x) => x.map((v) => v * 2); console.log(g([1, 2]), g(o)); try { ((x) => x.join())(o); } catch (e) { console.log(e.name); } console.log(((x) => x.join())([1, 2])); }
{ function from(x, f) { if (f) return Array.from(x, f); return Array.from(x); } console.log(from([1, 2], (x) => x * 2)); }
