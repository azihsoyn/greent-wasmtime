class T { static a: number = 1; static b: number = 0; static { this.b = T.a + 1; } static c: number = T.b + 1; static { var v = T.c * 2; console.log("block", v); } }
console.log(T.a, T.b, T.c);
function f(a: number): number { function g(...b: number[]): number { return b.length > 2 ? b.length + a : g(...b, 1); } return g(1); }
console.log(f(1));
console.log(Object.groupBy([1, 2, 3], (x: number): string => x % 2 ? "odd" : "even"), Map.groupBy([1, 2, 3], (x: number): number => x % 2));
const o = { get a(): number { return 1; }, x: 2 }; console.log(o);
