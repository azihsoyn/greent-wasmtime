// `Object.fromEntries` where a type that contains itself is wanted.
type Json = string | number | boolean | null | Json[] | { [k: string]: Json };
const size = (j: Json): number =>
  Array.isArray(j) ? j.reduce<number>((n, x) => n + size(x), 1)
    : j && typeof j === "object" ? Object.values(j).reduce<number>((n, x) => n + size(x), 1) : 1;
const merge = (a: Json, b: Json): Json =>
  a && b && typeof a === "object" && typeof b === "object" && !Array.isArray(a) && !Array.isArray(b)
    ? Object.fromEntries([...new Set([...Object.keys(a), ...Object.keys(b)])].map(k =>
        [k, k in a && k in b ? merge(a[k]!, b[k]!) : k in b ? b[k]! : a[k]!]))
    : b;
console.log(size({ a: [1, 2], b: null }));
const left: Json = { a: { x: 1 }, c: 1 };
console.log(merge(left, { a: { y: [2] }, d: null }), left);
console.log(merge([1], { a: 1 }), merge({ a: 1 }, "s"));

const wrap = (names: string[], v: Json): Json => Object.fromEntries(names.map(n => [n, v]));
console.log(wrap(["p", "q"], [true]), wrap([], 1));
const copy = (b: Json, depth: number): Json =>
  typeof b === "object" && b !== null && !Array.isArray(b)
    ? Object.fromEntries(Object.keys(b).map(k => [k, depth ? copy(b[k]!, depth - 1) : b[k]!])) : b;
const c = copy({ a: { b: { c: 1 } } }, 2);
console.log(JSON.stringify(c));
