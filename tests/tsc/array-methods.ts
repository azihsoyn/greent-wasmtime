// Array methods, spreads, `new Array` and functions of other arities.
class P { name: string; age: number; constructor(n: string, a: number) { this.name = n; this.age = a; } }
const show = (a: number[]): string => a.join(",");
const a = [3, 1, 2, 10, -4.5];
console.log(show(a.map((x) => x * 2)), show(a.map((x, i) => x + i)), a.map((x) => `<${x}>`).join(""));
console.log(show(a.filter((x) => x > 1)), show(a.filter((x) => x % 2)), a.filter((_, i) => i < 2).length);
console.log(a.reduce((s, x) => s + x, 0), a.reduce((s, x) => Math.max(s, x)), a.reduce((s, x) => s + x + ";", ""), a.reduceRight((s, x) => s + `${x} `, ""));
console.log(a.some((x) => x > 9), a.every((x) => x > 0), a.find((x) => x < 0), a.find((x) => x > 99), a.findIndex((x) => x === 2), a.findLast((x) => x > 2), a.findLastIndex((x) => x > 99));
console.log(a.indexOf(2), a.indexOf(3, 1), a.lastIndexOf(10), a.includes(10), a.includes(11), [NaN].includes(NaN), [NaN].indexOf(NaN), a.at(-1), a.at(0), a.at(9));
let total = 0; a.forEach((x, i, all) => { total += x * i + all.length; }); console.log(total);
console.log(show(a.slice()), show(a.slice(1, 3)), show(a.slice(-2)), show(a.slice(1, -1)), a.slice(5).length, show(a.concat([7, 8])), show(a.concat(9, [1])));
const s = a.slice().sort((x, y) => x - y); console.log(show(s), show(a), show(a.slice().sort()), show(s.reverse()), show(s));
console.log(["b", "a", "C", "ab"].sort().join(), [true, false].sort().join("-"), ["x"].join(), [1.5, null, undefined].join("|"));
const ps = [new P("a", 30), new P("b", 20), new P("c", 30), new P("d", 10)];
console.log(ps.sort((x, y) => y.age - x.age).map((p) => p.name + p.age).join(" "));
// Stable, over many runs.
const many: { k: number; i: number }[] = []; for (let i = 0; i < 100; i++) many.push({ k: (i * 7919) % 5, i });
many.sort((x, y) => x.k - y.k); let ok = true; for (let i = 1; i < 100; i++) if (many[i - 1].k > many[i].k || (many[i - 1].k === many[i].k && many[i - 1].i > many[i].i)) ok = false; console.log(ok, many[0].i, many[99].i);
const big: number[] = []; for (let i = 0; i < 1000; i++) big.push((i * 7919) % 1009); big.sort((x, y) => x - y); let up = true; for (let i = 1; i < 1000; i++) up = up && big[i - 1] <= big[i]; console.log(up, big[0], big[999]);
// push, pop, shift, unshift, splice, length.
const q: number[] = []; console.log(q.push(1, 2, 3), q.push(), q.push(...a), show(q)); console.log(q.pop(), q.shift(), q.unshift(8, 9), show(q));
const e: string[] = []; console.log(e.pop(), e.shift(), e.length); e.push("x"); const top = e.pop(); if (top !== undefined) console.log(top.length);
const sp = [0, 1, 2, 3, 4, 5]; console.log(show(sp.splice(1, 2)), show(sp)); console.log(sp.splice(1, 0, 7, 8, 9).length, show(sp)); console.log(show(sp.splice(-2)), show(sp)); console.log(show(sp.splice(0, 1, 5)), show(sp)); console.log(show(sp.splice(1, 2, 6)), show(sp));
sp.length = 1; console.log(show(sp), sp.length); sp.length = 0; console.log(sp.length);
// Spreads and new Array.
const sprd = [0, ...a, ...[7], 8]; console.log(show(sprd), [..."añ😀"].length, [..."abc"].join("-")); const copy = [...a]; copy[0] = 99; console.log(a[0], copy[0]);
const z = new Array<number>(3); z[1] = 5; console.log(z.length, z[1]); console.log(show(new Array(3).fill(7)), new Array<string>(2).fill("s").join(), show(new Array<number>(4).fill(1).fill(2, 1, 3)));
const grid = Array.from({ length: 3 }, (_, i) => new Array(3).fill(i)); grid[1][1] = 9; console.log(grid.map((r) => r.join("")).join("/"));
console.log(show(Array.from({ length: 4 }, (_, i) => i * i)), Array.from("héy").join("."), show(Array.from([1, 2], (x) => x + 1)), Array.isArray(a), Array.isArray("a"));
console.log(show([[1, 2], [3], [4]].flat()), show([1, 2].flatMap((x) => [x, x * 10])), Math.max(...a), Math.min(...a, -7), Math.max(1, 2, 3), Math.max());
// Functions with fewer parameters, or kept in variables.
const twice = (x: number): number => x * 2; function inc(x: number): number { return x + 1; } console.log(show(a.map(twice)), show(a.map(inc)));
type F3 = (a: number, b: string, c: boolean) => void; const log: string[] = []; const f3: F3 = (x) => { log.push(`${x}`); }; f3(1, "b", true); const g1 = (x: number): number => x; const f4: F3 = g1; f4(2, "", false); console.log(log.join());
const cbs: ((x: number) => number)[] = [twice, inc, (x) => x]; console.log(cbs.map((f) => f(5)).join(" "));
const names = ps.filter((p) => p.age > 10).map((p) => ({ n: p.name, l: p.name.length })); console.log(names.length, names[0].n, names[0].l);
const nested = [1, 2, 3].map((x) => [4, 5].map((y) => x * y).reduce((s, v) => s + v, 0)); console.log(show(nested));
const words = ["b", "a", "b"]; const counts = words.reduce<{ w: string; n: number }[]>((acc, w) => { const f = acc.find((c) => c.w === w); if (f) f.n++; else acc.push({ w, n: 1 }); return acc; }, []); console.log(counts.map((c) => c.w + c.n).join());
try { const none: number[] = []; none.reduce((x, y) => x + y); } catch (err) { if (err instanceof Error) console.log(err.message); }
