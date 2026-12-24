const keys = Array.from({ length: 20000 }, (_, i) => [i % 3]); const m = new Map<number[], number>(); keys.forEach((k, i) => m.set(k, i));
let s = 0; for (const k of keys) s += m.get(k)!; console.log(s, m.size, m.get([1])); const set = new Set<string | number[]>(["a", keys[0], keys[0]]); console.log(set.size, set.has(keys[0]), set.has([0]));
keys[5].push(9); console.log(m.get(keys[5]), keys[5]);
