// Aliasing of arrays, holes in ranges, sorting stability, default parameters.
const m = Array.from({ length: 3 }, () => Array<number>(3).fill(0));
m[1][1] = 5;
console.log(m);
const same = Array(2).fill([0]) as number[][];
same[0].push(1);
console.log(same, same[0] === same[1]);
let calls = 0;
const next = () => ++calls;
function dflt(a: number, b: number = a + next(), c: () => number = () => a + b) { a = 10; return [a, b, c()]; }
console.log(dflt(1), dflt(1, undefined), dflt(1, 5), calls);
const people = [{ n: "a", g: 2 }, { n: "b", g: 1 }, { n: "c", g: 2 }, { n: "d", g: 1 }];
console.log(people.sort((x, y) => x.g - y.g).map((p) => p.n).join(""));
console.log([10, 9, 1].sort(), ["b", undefined, "a"].sort());
const xs = [1, 2, 3, 4, 5];
for (const x of xs) if (x === 2) xs.splice(0, 1);
console.log(xs, xs.indexOf(9), xs.length = 2, xs);
const mp = new Map([["a", 1], ["b", 2]]);
for (const [k] of mp) { if (k === "a") { mp.delete("b"); mp.set("c", 3); } }
console.log([...mp.keys()], NaN === NaN, [NaN].includes(NaN), [NaN].indexOf(NaN), Object.is(-0, 0));
const st = new Set([1, 2, 3]); st.forEach((v) => { if (v < 3) st.delete(v); }); console.log(st);
console.log(0.1 + 0.2, 1e21, 1 / 3, -0, [-0], 5 % -3, -5 % 3, 2 ** 53 + 1, 7 / 0, (25).toString(2), (0.000001234).toString(), 1.005.toFixed(2));
console.log(parseInt("12px"), Number(""), Number(" 3 "), Number("0x1f"), +"1e3", parseFloat(".5a"), ~~-3.7, -7 >> 1, -7 >>> 28, 1 << 31);
