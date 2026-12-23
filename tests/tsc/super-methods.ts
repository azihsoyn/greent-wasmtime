// `super.m()` calls the parent's method, whatever overrides it.
class A {
  n: number = 1;
  name(): string { return "A"; }
  add(x: number): number { this.n += x; return this.n; }
  twice(x: number): number { return this.add(x) + this.add(x); }
  log(): void { console.log("A.log", this.name()); }
}
class B extends A {
  name(): string { return "B<" + super.name() + ">"; }
  add(x: number): number { return super.add(x * 2) + 0.5; }
  log(): void { super.log(); console.log("B.log"); }
}
// C has no `add`: `super.add` in D finds B's through it.
class C extends B {}
class D extends C {
  name(): string { return `D<${super.name()}>`; }
  add(x: number): number { const r = super.add(x); return r - 0; }
  later(): () => string { return () => super.name() + "!" + this.name(); }
  nested(): number { const f = (x: number): number => { const g = (): number => super.add(x); return g(); }; return f(3); }
  other(): string { return super.name(); }
}
const b = new B();
console.log(b.name(), b.add(1), b.twice(1), b.n);
b.log();
const d = new D();
console.log(d.name(), d.add(2), d.twice(1), d.n);
d.log();
console.log(d.later()(), d.nested(), d.other());
const a: A = d;
console.log(a.name(), a.add(1));
// Overflow past int32 and -0 through `super`.
class E extends A { add(x: number): number { return super.add(x); } neg(): number { return super.add(0) * -0; } }
const e = new E();
console.log(e.add(2147483647), e.add(2147483647), 1 / e.neg());
// In a constructor, after `super(...)`.
class F extends D { s: string; constructor() { super(); this.s = super.name(); } name(): string { return "F"; } }
const f = new F();
console.log(f.s, f.name());
// Generic classes.
class Box<T> { v: T; constructor(v: T) { this.v = v; } get(): T { return this.v; } }
class Loud<T> extends Box<T> { reads: number = 0; get(): T { this.reads++; return super.get(); } }
const l = new Loud<string>("x");
console.log(l.get(), l.get(), l.reads);
