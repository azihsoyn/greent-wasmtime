// Functions of one instance of a type in a list of those of `any`.
{ type Q<P> = { m: string; p: P }; type H<P> = (q: Q<P>) => string; const h: H<any> = (q: Q<{ id: string }>) => q.m + q.p.id; console.log(h({ m: "a", p: { id: "b" } })); }
{ type Q<P> = { m: string; p: P }; type H<P> = (q: Q<P>) => string; class A { hs: { h: H<any> }[] = []; on<P>(h: H<P>) { this.hs.push({ h }); return this; } } const a = new A().on<{ id: number }>((q) => q.p.id.toFixed(1)); const req = { m: "x", p: {} }; console.log(a.hs.map(({ h }) => h({ ...req, p: { id: 7 } }))); }
