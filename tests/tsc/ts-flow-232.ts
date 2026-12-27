// `infer` in methods and unions, and `typeof` in classes.
{ interface Job<I, O> { run(i: I): O } type Out<J> = J extends Job<any, infer O> ? O : "none"; class A { run(n: number) { return "x" + n; } } class B { go() { return 1; } } const o: Out<A> = "s"; const p: Out<B> = "none"; type U = Out<{ run: (a: string) => boolean }>; const u: U = true; console.log(o.length, p, u); }
{ type El<T> = T extends (infer U)[] | Set<infer U> ? U : T; const a: El<number[]> = 1; const b: El<Set<string>> = "b"; const c: El<boolean> = true; console.log(a + 1, b.length, c); }
