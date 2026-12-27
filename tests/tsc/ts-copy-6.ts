const t = (() => { const r = function* (a: number, b: number) { for (let i = a; i < b; i++) yield i; }; return [...r(0, 2)]; })(); console.log(t);
const range = function* (a: number, b: number) { for (let i = a; i < b; i++) yield i; };
console.log(Map.groupBy(range(0, 6), (n) => n % 3), [...range(0, 2)]);
