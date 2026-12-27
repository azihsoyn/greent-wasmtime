type Option<T> = { map<U>(f: (x: T) => U): Option<U>; or(d: T): T };
const some = <T>(x: T): Option<T> => ({ map: (f) => some(f(x)), or: () => x }); const none = <T>(): Option<T> => ({ map: () => none(), or: (d) => d });
console.log(some(2).map((x) => x * 2).map((x) => `v${x}`).or("-"), none<number>().map((x) => x + 1).or(9));
const parse = (s: string): Option<number> => { const n = Number(s); return Number.isNaN(n) ? none() : some(n); }; console.log(parse("12").map((n) => n / 5).or(0), parse("x").map((n) => [n]).or([]));
