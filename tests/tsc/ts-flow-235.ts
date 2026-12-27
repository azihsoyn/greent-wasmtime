// Numbers around the ends of an array.
const smooth = (xs: number[]) => xs.map((x, i) => {
  const near = [x];
  if (xs[i - 1] >= 0) near.push(xs[i - 1]);
  if (xs[i + 1] >= 0) near.push(xs[i + 1]);
  return near.reduce((a, b) => a + b, 0) / near.length;
});
console.log(smooth([1, 2, 6]), smooth([5]));
const peaks = (xs: number[]) => { const out: number[] = []; for (let i = 0; i < xs.length; i++) if (!(xs[i - 1] >= xs[i]) && !(xs[i + 1] >= xs[i])) out.push(i); return out; };
console.log(peaks([3, 1, 4, 1, 5]), peaks([]), peaks([1]));
const life = (g: number[][]) => g.map((row, y) => row.map((_, x) => {
  let n = 0;
  for (let dy = -1; dy <= 1; dy++) for (let dx = -1; dx <= 1; dx++) if ((dx || dy) && g[y + dy] && g[y + dy][x + dx] > 0) n++;
  return n === 3 || (n === 2 && g[y][x] > 0) ? 1 : 0;
}));
console.log(life([[0, 1, 0], [0, 1, 0], [0, 1, 0]]));
const merge = (a: number[], b: number[]) => { const out: number[] = []; let i = 0, j = 0; while (out.length < a.length + b.length) { if (a[i] <= b[j] || j >= b.length) out.push(a[i++]); else out.push(b[j++]); } return out; };
console.log(merge([1, 4, 9], [2, 3]), merge([], [1]), merge([2], []));
const diffs: number[] = []; const ys = [1, 4, 9]; for (let i = 0; i <= ys.length; i++) diffs.push(ys[i] - ys[i - 1]); console.log(diffs);
const sum = (xs: number[], n: number) => { let s = 0; for (let i = 0; i < n; i++) s += xs[i]; return s; }; console.log(sum([1, 2], 2), sum([1, 2], 3));
let below = 0; for (let i = 2; i < ys.length; i++) below += ys[i - 2]; console.log(below);
for (let i = 1; i < ys.length - 1; i++) console.log(ys[i - 1] + ys[i] + ys[i + 1]);
