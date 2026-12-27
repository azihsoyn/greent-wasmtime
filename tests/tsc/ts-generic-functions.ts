type Id = <T>(x: T) => T; const id: Id = (x) => x; const id2: Id = <U>(x: U): U => x; function named<T>(x: T): T { return x; } const id3: Id = named;
console.log(id(1) + 1, id("a").length, id2([1, 2]).length, id3({ a: 1 }).a); const twice = (f: Id) => [f(1), f(2)]; console.log(twice(id), twice(named), twice((x) => x));
const ops: { map: <A, B>(xs: A[], f: (a: A) => B) => B[]; first<T>(xs: T[]): T | undefined } = { map: (xs, f) => xs.map(f), first(xs) { return xs[0]; } };
console.log(ops.map([1, 2], (x) => `${x}!`), ops.first(["q"]), ops.first([] as number[])); console.log(typeof id, id === id, [id, id2].map((f) => f(3)));
