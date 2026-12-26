function f(a: string, end = "!") { return a + end; } const g = (e?: string) => f("a", e); console.log(g(), g("?"));
const h = (n: number, by = 2) => n * by; const o: { by?: number } = {}; console.log(h(3, o.by), h(3, 5)); class C { m(x = 1) { return x; } } const c = (x?: number) => new C().m(x); console.log(c(), c(4));
