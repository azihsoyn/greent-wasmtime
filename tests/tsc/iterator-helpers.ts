function* count(n: number): Generator<number> { for (let i = 0; i < n; i++) yield i; }
const words: string[] = count(6).filter((x) => x % 2 === 0).map((x) => "w" + x).toArray();
console.log(words, count(9).drop(7).toArray());
let sum = 0;
for (const x of count(100).take(4)) sum += x;
console.log(sum, count(5).reduce((a, x) => a + x, 0), count(5).find((x) => x > 2) ?? -1);
const a = new Set<string>(["x", "y"]), b = new Set<string>(["y", "z"]);
console.log(a.union(b).size, [...a.intersection(b)], a.isSubsetOf(a.union(b)));
console.log(a.values().map((s) => s.length).toArray(), a.values().every((s) => s.length === 1));
