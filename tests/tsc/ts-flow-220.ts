// Instances of `any` taken as others, and lists of them.
{ interface Pr<T> { make: (n: number) => T } class A { x = 2; } const m = new Map<string, Pr<any>>(); m.set("a", { make: () => new A() }); const p = m.get("a") as Pr<A> | undefined; console.log(p!.make(1).x); }
{ interface Pr<T> { make: (n: number) => T } class A { x = 2; } const m = new Map<string, Pr<any>>(); m.set("a", { make: () => new A() }); const p = m.get("a") as Pr<A>; console.log(p.make(1).x); }
{ interface Pr<T> { make: (n: number) => T } class A { x = 2; } const p = { make: () => new A() } as Pr<any>; const q = p as Pr<A>; console.log(q.make(1).x); }
{ interface Pr<T> { make: (n: number) => T } const p: Pr<any> = { make: (n: number) => n + 1 }; const q = p as Pr<number>; console.log(q.make(1)); }
{ interface Pr<T> { v: T } const p: Pr<any> = { v: 3 }; const q = p as Pr<number>; console.log(q.v + 1); }
{ interface Pr<T> { v: T } const m = new Map<string, Pr<any>>([["a", { v: 3 }]]); const q = m.get("a") as Pr<number> | undefined; console.log(q!.v + 1, m.get("b") as Pr<number> | undefined); }
{ interface T<V = unknown> { readonly name: string; run(): V } const a: T<number> = { name: "a", run: () => 1 }, b: T<string> = { name: "b", run: () => "x" }; const all: T<any>[] = [a, b]; console.log(all.map((t) => t.name + t.run()), all.includes(a), all.indexOf(b)); }
