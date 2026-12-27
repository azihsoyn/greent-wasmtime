// Methods whose result type only a class below writes, and generic classes that make each other.
{ class B { get size() { return 1; } } class H extends B { s = 5; get size(): number { return this.s; } } class K extends B { get size() { return 7; } } console.log(new H().size, new B().size + 0.5, [new H(), new B(), new K()].map((b: B) => b.size)); }
{ class A { name() { return "a"; } hi() { return this.name() + "!"; } } class C extends A { name(): string { return "c"; } } console.log(new A().hi(), new C().hi()); }
{ class A { of(n: number) { return [n]; } } class C extends A { of(n: number): number[] { return [n, n]; } } class E extends C { of(n: number) { return super.of(n).concat(1.5); } } console.log(new A().of(1), new C().of(2), new E().of(3)); }
{ type T = { a: number | undefined; b: string }; const o: Record<string, unknown> = { b: "x" }; const t = o as T; console.log(t, Object.keys(t), "a" in t, t.a); }
{ type T = { a: number | undefined; b: string }; const t: T = { a: undefined, b: "x" }; console.log(t, Object.keys(t)); }
{ type T = { a: number | undefined; b: string }; const o: Record<string, unknown> = { a: 3, b: "x" }; console.log(o as T, JSON.stringify(o as T)); }
