// Arrow functions as fields where a class above has a method, and optional methods of interfaces.
{
  abstract class B { abstract area(): number; twice() { return this.area() * 2; } } class C extends B { r = 2; area = () => this.r; } console.log(new C().twice());
}
{
  abstract class B { abstract area(): number; twice() { return this.area() * 2; } } class C extends B { r = 2; area = () => this.r; } class D extends B { area() { return 5; } } const all: B[] = [new C(), new D()]; console.log(all.map(b => b.area() + b.twice()));
}
{
  abstract class A { abstract area(k: number): number; twice() { return this.area(1) * 2; } } class C extends A { r = 3; area = (k: number): number => { const z = this.r; return z * k; }; } console.log(new C().twice(), new C().area(5));
}
{
  abstract class A { abstract area(k: number): number; } class C extends A { r = 3; area: (k: number) => number = (k) => this.r * k; } const xs: A[] = [new C()]; console.log(xs.map(x => x.area(2)));
}
{
  abstract class A { abstract load(k: string): Promise<string>; } class C extends A { p = "x"; load = async (k: string) => this.p + k; } const a: A = new C(); console.log(await a.load("y"));
}
{
  abstract class A<T> { abstract show(t: T): string; } class B extends A<number> { show = (t: number) => `n${t}`; } class D extends A<string> { show(t: string) { return t; } } console.log(new B().show(1), new D().show("q"));
}
{
  abstract class A { abstract area(): number; } class C extends A { r = 3; area = () => this.r; } const c = new C(); const f = c.area; console.log(f(), [1, 2].map(c.area));
}
{
  abstract class A { abstract area(): number; } class C extends A { r = 3; area = () => this.r; } console.log(new C());
}
{
  abstract class A { abstract area(): number; } class C extends A { r = 3; area = () => this.r; } console.log(Object.keys(new C()), JSON.stringify(new C()));
}
{
  class A { area() { return 1; } } class C extends A { r = 3; area = () => this.r; } console.log(new C().area());
}
{
  abstract class A { abstract on(e: { x: number }, n?: number): void; } class C extends A { log: string[] = []; on = ({ x }: { x: number }, n = 5) => { [1, 2].forEach(k => this.log.push(`${x}-${n}-${k}`)); }; } const c = new C(); c.on({ x: 1 }); [{ x: 7 }].forEach(c.on); console.log(c.log);
}
{
  interface Shape { readonly name: string; area(): number; transform?(m: number): Shape } class Sq implements Shape { name = "sq"; w: number; constructor(w: number) { this.w = w; } area() { return this.w ** 2; } transform(m: number) { return new Sq(this.w * m); } } class Ci implements Shape { name = "ci"; area() { return 3; } } const all: Shape[] = [new Sq(2), new Ci()]; for (const s of all) console.log(s.name, s.transform?.(3).area().toFixed(3) ?? "fixed");
}
{
  interface Shape { name: string; area(): number } class Sq implements Shape { name = "sq"; area() { return 4; } } const all: Shape[] = [new Sq()]; for (const s of all) console.log(`${s}`);
}
{
  interface Shape { name: string; area(): number } class Sq implements Shape { name = "sq"; area() { return 4; } toString() { return "Sq!"; } } const all: Shape[] = [new Sq()]; for (const s of all) console.log(`${s}`, String(s), "" + s);
}
{
  interface Shape { name: string; area(): number } class Sq implements Shape { name = "sq"; area() { return 4; } toString() { return "Sq!"; } } const all: Shape[] = [new Sq()]; console.log(Object.keys(all[0]!), all[0]);
}
{
  interface S { n: string; tr?(m: number): number } class A implements S { n = "a"; tr(m: number) { return m; } } class B implements S { n = "b"; } const all: S[] = [new A(), new B()]; for (const s of all) console.log(s.tr?.(3));
}
{
  interface S { n: string; tr?(m: number): S } class A implements S { n = "a"; tr(m: number): S { return this; } } class B implements S { n = "b"; } const all: S[] = [new A(), new B()]; for (const s of all) console.log(s.tr?.(3).n);
}
{
  interface S { n: string; tr?(m: number): S } class A implements S { n = "a"; tr(m: number) { return new A(); } } class B implements S { n = "b"; } const all: S[] = [new A(), new B()]; for (const s of all) if (s.tr) console.log(s.tr(3).n);
}
{
  interface P { name: string; setup?(app: string[]): void; done?(): void } class X implements P { name = "x"; n = 0; setup(app: string[]) { this.n++; app.push(this.name + this.n); } } class Y implements P { name = "y"; done() { console.log("done", this.name); } } const ps: P[] = [new X(), new Y()], app: string[] = []; for (const p of ps) { p.setup?.(app); if (p.setup) p.setup(app); p.done?.(); } console.log(app);
}
{
  interface P { load?(k: string): Promise<number> } class X implements P { async load(k: string) { return k.length; } } class Y implements P { } const ps: P[] = [new X(), new Y()]; for (const p of ps) console.log(await p.load?.("abc"));
}
export {};
