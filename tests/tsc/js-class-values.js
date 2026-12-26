// Classes as values.
class A { constructor(x) { this.x = x; } go() { return "a" + this.x; } static kind = "k"; static make(...a) { return new this(...a); } }
class B extends A { go() { return "b" + this.x; } clone() { return new this.constructor(this.x + 1); } }
class C {}
const D = A;
console.log(new D(1).x, new D(2) instanceof A, new D(3) instanceof D, D === A, D.kind, D.make(4).go(), D.name, D.length, typeof D, D);
const reg = { a: A, b: B };
for (const k in reg) console.log(k, new reg[k](1).go(), new reg.a(2).go());
for (const [k, E] of new Map([["a", A], ["b", B]])) console.log(k, new E(5), E.name);
console.log([A, B].map((E) => new E(6)), [A, B, C, TypeError, Object], { A });
// Static members from another class.
console.log(B.make(7).go(), A.make(7).go(), B.kind, B.make(1).clone().go());
class Count { static #n = 0; static next() { return ++this.#n; } static s = 1; }
console.log(Count.next(), Count.next(), Count.s);
Count.s = 5;
console.log(Count.s);
// Where the class is known only as it runs.
const create = (E, ...args) => new E(...args), isA = (x, E) => x instanceof E;
console.log(create(A, 8).go(), create(C), isA(new B(1), A), isA(new A(1), B), isA(1, A), isA(new TypeError("e"), Error), isA([], Array), isA({}, Object));
try { const n = 5; create(n); } catch (e) { console.log(e instanceof TypeError); }
const kind = (x) => { switch (x.constructor) { case A: return "A"; case B: return "B"; case Object: return "object"; case Array: return "array"; case String: return "string"; default: return "?"; } };
console.log(kind(new A(1)), kind(new B(1)), kind({}), kind([]), kind("s"), kind(new C()), new B(1).constructor.name);
// Class expressions.
const { Foo } = { Foo: class Foo { hi() { return "foo"; } } };
const shapes = { circle: class { area() { return 3; } }, square: class { area() { return 4; } } };
const mk = () => class { hi() { return "anon"; } }, K = mk();
console.log(new Foo().hi(), new K().hi(), Foo.name, shapes);
for (const k in shapes) console.log(k, new shapes[k]().area());
// Of the language.
const types = { str: String, num: Number, date: Date, map: Map }, E = TypeError;
console.log(types.str(5), types.num("7"), new types.date(0).getTime(), new types.map([[1, 2]]).get(1));
try { throw new E("x"); } catch (e) { console.log(e instanceof TypeError, e.message, e.constructor === TypeError); }
class Base { constructor() { if (new.target === Base) throw new TypeError("abstract"); this.n = new.target.name; } }
class Derived extends Base {}
console.log(new Derived().n);
try { new Base(); } catch (e) { console.log(e.message); }
class My extends Error { constructor(m) { super(m); this.name = this.constructor.name; } }
class My2 extends My {}
try { throw new My2("bad"); } catch (e) { console.log(e.name, e.message, e instanceof My, e.constructor === My2); }
// Handlers by class.
class Bus { constructor() { this.h = new Map(); } on(E, f) { this.h.set(E, f); return this; } emit(e) { const f = this.h.get(e.constructor); return f ? f(e) : "none"; } }
console.log(new Bus().on(A, (e) => "got " + e.x).emit(new A(3)), new Bus().emit(new C()));
{ const A = 1; console.log(A); }
class R { static all = new Map(); static add(k, P) { R.all.set(k, P); return P; } static make(k, ...a) { return new (R.all.get(k))(...a); } }
R.add("p", class P { constructor(x, y) { this.x = x; this.y = y; } sum() { return this.x + this.y; } });
console.log(R.make("p", 1, 2).sum(), R.all);
