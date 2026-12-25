const grid = []; for (let y = 0; y < 3; y++) { const row = []; for (let x = 0; x < 3; x++) row[x] = x + y; grid[y] = row; }
grid[1][1]++; grid[2][0] += 10; grid[0][2]--; console.log(grid);
const parts = "a,b".split(","); console.log(parts[5], parts[0].length, parts[1] + 1);
const w = [1, 2, 3]; [w[0], w[2]] = [w[2], w[0]]; console.log(w);
let i = 0; const st = []; st[st.length] = "p"; st[i++] = "q"; console.log(st, i);
const isEven = (n) => n % 2 === 0; console.log([1, 2, 3, 4].filter(isEven), [..."hey"].reverse().join(""));
function swap(a, i, j) { const t = a[i]; a[i] = a[j]; a[j] = t; }
function qs(a, lo = 0, hi = a.length - 1) { if (lo >= hi) return a; const p = a[hi]; let k = lo; for (let j = lo; j < hi; j++) if (a[j] < p) swap(a, j, k++); swap(a, k, hi); qs(a, lo, k - 1); qs(a, k + 1, hi); return a; }
console.log(qs([5, 3, 9, 1, 5, 2]), qs(["b", "a", "c"]));
console.log(true + 1, null + 1, undefined + 1, "3" - 1, "a" < "b", 2 < "10", null == undefined, 0 == "", NaN != NaN);
