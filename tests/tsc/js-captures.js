{ function f(k) { class L { m() { return k; } } return new L().m(); } console.log(f(3), f("a")); }
{ function f(k) { class L { constructor(x) { this.x = x + k; } get y() { return this.x * k; } } return new L(1); } console.log(f(3).y, f(2)); }
{ function counter() { let n = 0; class C { inc() { n++; return this; } get n() { return n; } } return { make: () => new C(), get: () => n }; } const c = counter(); c.make().inc().inc(); c.make().inc(); console.log(c.get(), counter().get(), c.make().n); }
{ function f(k) { class L { v = k * 2; w = () => k; } const l = new L(); return [l.v, l.w(), l]; } console.log(f(4)); }
{ function f(k) { class A { a() { return k; } } class B extends A { constructor() { super(); this.b = k; } c() { return this.a() + this.b; } } return new B(); } console.log(f(2).c(), f(2)); }
{ function f(k) { class A { constructor(x) { this.x = x; } a() { return k + this.x; } } class B extends A { b() { return this.a() * 2; } } return new B(5).b(); } console.log(f(2)); }
{ function f(k) { class N { constructor(v) { this.v = v; } next() { return new N(this.v + k); } } return new N(1).next().next().v; } console.log(f(10)); }
{ function f(log) { const help = (x) => "<" + x + ">"; class T { s(x) { log.push(help(x)); return [1, 2].map((y) => help(y + x)); } } return new T().s(1); } const o = []; console.log(f(o), o); }
{ function f() { class A { m() { return later(1) + z; } } function later(x) { return x + 1; } const z = 5; return new A().m(); } console.log(f()); }
{ { const k = 1; class L { m() { return k; } } console.log(new L().m()); } }
{ const mk = (name) => { class E extends Error { constructor(m) { super(name + m); this.name = name; } } return (m) => new E(m); }; console.log(String(mk("X")("y")), mk("X")("y") instanceof Error); }
{ function f(k) { class L { #p = k; static of(x) { return new L(x); } g() { return this.#p; } } const l = new L(); return [l instanceof L, l.g()]; } console.log(f(1)); }
{ function f() { const seen = new Set(); class V { visit(n) { if (seen.has(n)) return 0; seen.add(n); return 1 + (n > 0 ? this.visit(n - 1) : 0); } } return new V().visit(3) + seen.size; } console.log(f()); }
{ const t = (() => { let id = 0; class Task { constructor(n) { this.id = ++id; this.n = n; } } return { add: (n) => new Task(n) }; })(); t.add("a"); console.log(t.add("b")); }
{ function f(a) { let { x, y = 2 } = a; class P { s() { x++; return x + y; } } const p = new P(); return [p.s(), p.s(), x]; } console.log(f({ x: 1 })); }
{ function f(n) { n = n + 1; class P { s() { return n; } } n *= 2; return new P().s(); } console.log(f(1)); }
{ const out = []; for (const x of [1, 2]) { class P { g() { return x; } } out.push(new P()); } console.log(out.map((p) => p.g())); }
{ function f() { var t = 0; for (var i = 0; i < 3; i++) { t += i; } class P { g() { return t; } } t++; return new P().g(); } console.log(f()); }
{ function f() { let q; class P { set(x) { q = x; } get() { return q; } } const a = new P(), b = new P(); a.set(5); [q] = [q + 1]; return b.get(); } console.log(f()); }
{ function f(k) { const o = { k }; class P { g() { const k = 9; return o.k + k; } h(k) { return k + o.k; } j() { return { k }; } } const p = new P(); return [p.g(), p.h(1), p.j()]; } console.log(f(3)); }
{ function outer(a) { function inner(b) { class P { g() { return a + b; } } return new P(); } return inner(2).g() + inner(3).g(); } console.log(outer(10)); }
{ function f(k) { class A { constructor(o) { this.o = o; } g() { return k; } } class B { mk() { return new A(this); } } return new B().mk().g(); } console.log(f(4)); }
{ function f(k) { class A { g() { class Z { h() { return k + 1; } } return new Z().h(); } } return new A().g(); } console.log(f(4)); }
{ function f(k) { class A { static make(x) { return new A(x + k); } constructor(v) { this.v = v; } } return A.make(1).v; } console.log(f(4)); }
{ function f(xs) { class It { [Symbol.iterator]() { let i = 0; return { next: () => i < xs.length ? { value: xs[i++], done: false } : { value: undefined, done: true } }; } } return [...new It()]; } console.log(f([1, 2])); }
{ function f(k) { class A extends Map { g() { return this.size + k; } } const a = new A([[1, 2]]); return [a.g(), a]; } console.log(f(1)); }
{ function f(name) { function P(x) { this.x = x; } P.prototype.g = function () { return name + this.x; }; return new P(1).g(); } console.log(f("n")); }
{ try { (() => { throw 5; })(); } catch (e) { class P { g() { return e; } } console.log(new P().g()); } }
{ const api = (() => { let n = 0; class Q { push() { return ++n; } } const q = new Q(); q.push(); return { q, size: () => n }; })(); api.q.push(); console.log(api.size()); }
{ const xs = [1, 2]; class It { [Symbol.iterator]() { let i = 0; return { next: () => i < xs.length ? { value: xs[i++], done: false } : { value: undefined, done: true } }; } } console.log([...new It()]); }
{ class It { constructor(xs) { this.xs = xs; } [Symbol.iterator]() { let i = 0; const xs = this.xs; return { next: () => ({ value: xs[i++], done: i > xs.length }) }; } } console.log([...new It([1, 2])]); for (const x of new It([3])) console.log(x); }
{ class It { constructor(xs) { this.xs = xs; } [Symbol.iterator]() { let i = 0; const xs = this.xs; return { next() { if (i < xs.length) return { value: xs[i++], done: false }; return { done: true }; } }; } } console.log([...new It([1, 2])]); const [a] = new It([7]); console.log(a, Math.max(...new It([4, 5])), new Set(new It([1, 1])), Array.from(new It([8]))); }
{ class R { constructor(n) { this.n = n; this.i = 0; } [Symbol.iterator]() { return this; } next() { return this.i < this.n ? { value: this.i++, done: false } : { value: undefined, done: true }; } } console.log([...new R(3)]); for (const x of new R(2)) console.log(x); }
{ function It(n) { this.n = n; } It.prototype[Symbol.iterator] = function* () { for (let i = 0; i < this.n; i++) yield i; }; console.log([...new It(3)]); }
{ class It { constructor(xs) { this.xs = xs; } [Symbol.iterator]() { let i = 0; const xs = this.xs; return { next: () => ({ value: xs[i++], done: i > xs.length }) }; } } console.log([...new It([1, 2])]); }
{ class It { constructor(xs) { this.xs = xs; } [Symbol.iterator]() { let i = 0; const xs = this.xs; return { next: () => ({ value: xs[i++], done: i > xs.length }) }; } } for (const x of new It([3])) console.log(x); }
{ class It { constructor(xs) { this.xs = xs; } [Symbol.iterator]() { let i = 0; const xs = this.xs; return { next() { if (i < xs.length) return { value: xs[i++], done: false }; return { done: true }; } }; } } console.log(new Set(new It([1, 1]))); }
{ class It { constructor(xs) { this.xs = xs; } [Symbol.iterator]() { let i = 0; const xs = this.xs; return { next() { if (i < xs.length) return { value: xs[i++], done: false }; return { done: true }; } }; } } console.log(Array.from(new It([8])), Math.max(...new It([4, 5]))); }
{ class It { constructor(xs) { this.xs = xs; } [Symbol.iterator]() { let i = 0; const xs = this.xs; return { next() { if (i < xs.length) return { value: xs[i++], done: false }; return { done: true }; } }; } } function* g() { yield* new It([1, 2]); } console.log([...g()]); const [a, b] = new It([7]); console.log(a, b); console.log(new Map(new It([[1, 2]]))); }
{ class It { constructor(xs) { this.xs = xs; } [Symbol.iterator]() { return this.xs[Symbol.iterator](); } } console.log([...new It([1, 2])]); for (const x of new It("ab")) console.log(x); }
{ const f = (x) => { const it = x[Symbol.iterator](); const a = it.next(); return [a.value, a.done, [...it]]; }; console.log(f([1, 2, 3]), f("abc"), f(new Set([4, 5])), f(new Map([[1, 2]])), f([])); }
{ class Tree { constructor(v, ...kids) { this.v = v; this.kids = kids; } *[Symbol.iterator]() { yield this.v; for (const k of this.kids) yield* k; } } console.log([...new Tree(1, new Tree(2), new Tree(3, new Tree(4)))]); }
{ function* g() { yield 1; yield 2; } const f = (x) => x[Symbol.iterator]().next(); console.log(f(g()), f([])); try { f(5); } catch (e) { console.log(e.name); } }
async function later(k) { class A { async g() { await null; return k; } *h() { yield k; } } const a = new A(); return [await a.g(), ...a.h()]; } later(6).then((x) => console.log(x));
