function outer(n) { function inner(k) { return k > 0 ? inner(k - 1) + n : 0; } return inner(3); } console.log(outer(2));
const compose = (f, g) => (x) => f(g(x)); console.log(compose((x) => x + 1, (x) => x * 2)(5)); const inc = (x) => x + 1; console.log(compose(inc, inc)(1), compose(inc, String)(1));
function mk() { let c = 0; return { inc() { return ++c; }, get() { return c; } }; } const m = mk(); m.inc(); m.inc(); console.log(m.get());
function curry(a) { return function (b) { return a + b; }; } console.log(curry(1)(2), curry("a")("b"));
const handlers = { a: (x) => x * 2, b: (x) => x + "?" }; for (const k in handlers) console.log(handlers[k](3));
let cb = null; function on(f) { cb = f; } on((x) => x + 1); console.log(cb(1), cb("s")); let s = ""; for (let i = 0; i < 3; i++) s += i; console.log(s);
function sum(...xs) { let t = 0; for (const x of xs) t += x; return t; } console.log(sum(1, 2, 3), sum("a", 1)); function va(a, b) { return [a, b]; } console.log(va(...[1, 2]), va(1), va(1, 2, 3));
let x = 5; { let x = "in"; console.log(x); } console.log(x); switch (x) { case 5: { let y = 1; y = "z"; console.log(y); } }
class G { get w() { return this._w; } set w(v) { this._w = v; } static make(a) { const g = new G(); g.w = a; return g; } } console.log(G.make(1).w, G.make("t").w); const h = new G(); h.w = 4; console.log(h.w * 2);
class S1 { #p = 0; bump() { this.#p += 1; return this.#p; } } const s1 = new S1(); s1.bump(); console.log(s1.bump());
let a = 1, b = "two"; [a, b] = [b, a]; console.log(a, b); for (let i = 0, n = 3; i < n; i++) if (i === 2) console.log(i, n);
let big = 2147483647; big++; console.log(big, big | 0, -0 === 0, 1 / -0); let neg = 0; neg = -neg; console.log(1 / neg, 7 % -7, -7 % 7);
function rec(n) { if (n === 0) return "done"; return rec(n - 1); } console.log(rec(3)); const fact = (n) => (n <= 1 ? 1 : n * fact(n - 1)); console.log(fact(5), fact(20));
let und; for (let i = 0; i < 2; i++) { let fresh; console.log(fresh); fresh = i; } console.log(und ?? "dflt", und?.x, typeof und);
