// Symbols as values, and as the names of properties.
const hidden = Symbol("hidden"), run = Symbol("run");
class A { constructor() { this[hidden] = 5; this.v = 1; } get() { return this[hidden]; } [run](x) { return this.v + x; } go(x) { return this[run](x); } }
const a = new A();
console.log(a.get(), a[hidden], Object.keys(a), a[run](1), a.go(2), hidden in a, JSON.stringify(a));
for (const k of [hidden, "v", Symbol("hidden")]) console.log(a[k], k in a);
for (const k of [run]) console.log(a[k](4), typeof a[k]);
class List { constructor() { this.xs = [1, 2, 3]; } *[Symbol.iterator]() { for (const x of this.xs) yield x * 2; } }
console.log([...new List()], Array.from(new List()), typeof new List()[Symbol.iterator]);
{ const s = Symbol("a"); console.log(typeof s, s.toString(), String(s), s.description, s === s, s === Symbol("a")); console.log(s, [s], { s }); }
{ const Color = Object.freeze({ RED: Symbol("red"), BLUE: Symbol("blue") }); const f = (c) => { switch (c) { case Color.RED: return "r"; case Color.BLUE: return "b"; default: return "?"; } }; console.log(f(Color.RED), f(Color.BLUE), f(1)); }
{ const o = { [hidden]: 1, b: 2 }; console.log(o[hidden], Object.keys(o), hidden in o, run in o, JSON.stringify(o), Object.entries(o)); console.log({ ...o }[hidden], Object.assign({}, o)[hidden]); delete o[hidden]; console.log(o[hidden], hidden in o); }
{ const o = { *[Symbol.iterator]() { yield 1; yield 2; } }; console.log([...o]); for (const x of o) console.log(x); }
{ const o = { from: 1, to: 3, [Symbol.iterator]() { let c = this.from, t = this.to; return { next() { return c <= t ? { done: false, value: c++ } : { done: true, value: undefined }; } }; } }; console.log(Math.max(...o), [...o]); }
{ const o = { a: 1 }; const tag = Symbol.for("tag"); o[tag] = 7; console.log(Symbol.for("tag") === tag, o[Symbol.for("tag")], Symbol.keyFor(tag), Symbol.keyFor(Symbol("z")), JSON.stringify({ a: Symbol("x"), b: 1 })); }
{ const mk = () => { const p = Symbol("p"); return { p, o: { [p]: 1 } }; }; const a = mk(), b = mk(); console.log(a.o[a.p], a.o[b.p], a.p === b.p); }
{ const s = Symbol(), m = new Map([[s, 1]]); console.log(m.get(s), m.get(Symbol()), new Set([s]).has(s), m, s.toString(), s.description); }
{ const hidden = "a"; console.log({ a: 5 }[hidden]); }
// What `typeof` says of an `any`.
const kind = (x) => typeof x === "symbol" ? "sym " + String(x) : typeof x === "object" ? "obj" : typeof x;
console.log(kind(Symbol("q")), kind({}), kind(null), kind([1]), kind(1), kind(() => 1), kind(Symbol.iterator), kind(undefined));
