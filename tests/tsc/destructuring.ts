type P = { x: number; y: number; name?: string };
const p: P = { x: 1, y: 2 };
const { x, y: why, name = "none" } = p;
console.log(x, why, name);
const [a, b = 7, ...rest] = [1, 2, 3, 4];
console.log(a, b, rest.join(","));
const [c, d = 7] = [5];
console.log(c, d);
let m = 1, n = 2;
[m, n] = [n, m];
console.log(m, n);
function dist({ x, y }: P, scale: number = 2): number { return (x * x + y * y) * scale; }
console.log(dist(p), dist({ x: 3, y: 4 }, 1));
function after(v: number, w: number = v + 1): number { return v * 10 + w; }
console.log(after(1), after(1, 5), after(2, undefined));
const pts: P[] = [{ x: 1, y: 2, name: "a" }, { x: 3, y: 4 }];
for (const { x, name = "?" } of pts) console.log(x, name);
console.log(pts.map(({ x, y }) => x + y).join(" "));
const line = { from: { x: 0, y: 1 }, to: { x: 2, y: 3 } };
const { from: { y: fy }, to: { x: tx } } = line;
console.log(fy, tx);
function outer(k: number): number {
  return twice(k) + fact(5);
  function twice(v: number): number { return v * 2; }
  function fact(v: number): number { return v < 2 ? 1 : v * fact(v - 1); }
}
console.log(outer(4));
function later(xs: number[]): number {
  let total = 0;
  const k = xs.length;
  for (const x of xs) add(x);
  return total * k;
  function add(x: number, by = 1): void { total += scaled(x) * by; }
  function scaled(x: number): number { return x * k; }
}
console.log(later([1, 2, 3]));
function even(n: number): boolean {
  function ev(n: number): boolean { return n === 0 || od(n - 1); }
  function od(n: number): boolean { return n !== 0 && ev(n - 1); }
  return ev(n);
}
console.log(even(10), even(7));
if (even(2)) { const k = 3; function h(): number { return k; } console.log(h()); }
type Link = { link: Link | null; n: number };
let link: Link | null = { link: null, n: 7 };
let count = 0;
({ link, n: count } = link);
console.log(link === null, count);
