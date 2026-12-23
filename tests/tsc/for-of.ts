// `for...of` over arrays and strings, and labels.
let sum = 0;
for (const x of [1, 2.5, -0, 2147483647]) sum += x;
console.log(sum);
const names = ["a", "b", "c"];
for (const n of names) { if (n === "b") continue; console.log(n); }
for (let n of names) { n += "!"; console.log(n); }
// The array may grow or shrink while it is iterated, and be replaced.
let grow = [1, 2, 3];
const seen: number[] = [];
for (const x of grow) { seen.push(x); if (x < 3) grow.push(x + 10); if (x === 11) grow = [100]; }
let line = "";
for (const x of seen) line += `${x} `;
console.log(line, seen.length);
const stack = [1, 2, 3, 4];
for (const x of stack) { stack.pop(); console.log(x); }
// Each pass has its own variable.
const fs: (() => number)[] = [];
for (const x of [1, 2, 3]) fs.push(() => x * 2);
let twice = 0;
for (const f of fs) twice = twice * 10 + f();
console.log(twice);
// Strings, a code point at a time, with lone surrogates.
let parts = "";
for (const c of "aé😀\ud83dz\ude00") parts += `${c.length}`;
console.log(parts);
for (const c of "日本😀") console.log(c);
for (const c of "") console.log("never", c);
class P { v: number; constructor(v: number) { this.v = v; } }
let ps = 0;
for (const p of [new P(1), new P(2)]) ps += p.v;
for (const row of [[1, 2], [3]]) for (const x of row) ps += x * 10;
console.log(ps);
// The array is computed once.
function make(): number[] { console.log("make"); return [1, 2]; }
for (const x of make()) console.log(x);
// Labels.
function find(grid: number[][], want: number): string {
  let at = "none", steps = 0;
  rows: for (let y = 0; y < grid.length; y++) {
    for (const x of grid[y]) {
      steps++;
      if (x === want) { at = `row ${y}`; break rows; }
      if (x < 0) continue rows;
    }
    steps += 100;
  }
  return `${at} ${steps}`;
}
const grid = [[1, 2], [-1, 9, 9], [3, 4]];
console.log(find(grid, 3), find(grid, 9), find(grid, 2));
let w = 0;
outer: while (true) {
  do {
    w++;
    if (w % 2 === 0) continue outer;
    if (w > 6) break outer;
    switch (w) { case 3: continue outer; case 5: break; default: w++; }
  } while (w < 100);
}
console.log(w);
block: { if (w > 0) break block; console.log("skipped"); }
// Through `finally`.
function through(): string {
  let s = "";
  a: for (const x of [1, 2, 3, 4]) {
    b: for (const y of [1, 2, 3]) {
      try { try { if (x === 2) continue a; if (y === 2) continue b; if (x === 3) break a; s += `${x}${y} `; } finally { s += "f"; } } finally { s += "g"; }
    }
  }
  return s;
}
console.log(through());
function first(xs: string[]): string { for (const x of xs) if (x.length > 1) return x; return "?"; }
console.log(first(["a", "bc", "def"]), first([]));
for (var v of [7, 8]) {}
console.log(v);
