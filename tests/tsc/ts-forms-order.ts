// Order of evaluation, closures in loops, labels and finally.
const log: string[] = [];
const t = <T>(s: string, v: T): T => { log.push(s); return v; };
const o = { [t("k", "key")]: t("v", 1), z: t("z", 2) };
console.log(o, log.join(""));
const arr = [1, 2, 3];
let i = 0;
arr[i++] = arr[i++] + 10;
console.log(arr, i);
const fs: (() => number)[] = [];
for (let j = 0; j < 3; j++) { fs.push(() => j); j += 0; }
console.log(fs.map((f) => f()));
outer: for (const x of [1, 2, 3]) { for (const y of [1, 2, 3]) { if (y === 2) continue outer; if (x === 3) break outer; console.log(x, y); } }
function f(): string { try { throw new Error("a"); } catch (e) { return "c" + (e as Error).message; } finally { log.push("fin"); } }
console.log(f(), log[log.length - 1]);
function g(): number { for (;;) { try { return 1; } finally { break; } } return 2; }
console.log(g());
let s = "";
switch (3 as number) { case 1: s += "1"; default: s += "d"; case 2: s += "2"; break; case 4: s += "4"; }
console.log(s);
console.log([3, 1, 2].toSorted(), [1, 2, 3].at(-1), [..."añ😀"].length, "abc".at(-1));
const x = { a: { b: null as null | { c: number } } };
console.log(x.a.b?.c ?? "none", (x.a.b = { c: 4 }).c, x.a.b?.c);
