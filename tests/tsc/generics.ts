// Generic functions: explicit and inferred type arguments, closures typed
// by what is inferred, generics calling generics, recursion.
function id<T>(x: T): T {
  return x;
}
function first<T>(xs: T[]): T {
  return xs[0];
}
function map<T, U>(xs: T[], f: (x: T) => U): U[] {
  const out: U[] = [];
  for (let i = 0; i < xs.length; i++) out.push(f(xs[i]));
  return out;
}
function filter<T>(xs: T[], keep: (x: T) => boolean): T[] {
  const out: T[] = [];
  for (let i = 0; i < xs.length; i++) if (keep(xs[i])) out.push(xs[i]);
  return out;
}
function reduce<T, A>(xs: T[], f: (acc: A, x: T) => A, init: A): A {
  let acc = init;
  for (let i = 0; i < xs.length; i++) acc = f(acc, xs[i]);
  return acc;
}
function pair<A, B>(a: A, b: B): string {
  return `${a}/${b}`;
}
console.log(id(5), id("five"), id<boolean>(true), first([3, 1, 2]), first(["x", "y"]));
const nums: number[] = [1, 2, 3, 4, 5, 6];
const squares = map(nums, (n) => n * n);
const labels = map(nums, (n) => `#${n}`);
const evens = filter(nums, (n) => n % 2 === 0);
const total = reduce(squares, (acc, x) => acc + x, 0);
const joined = reduce(labels, (acc, s) => acc + s, "");
console.log(squares.length, squares[5], labels[2], evens.length, evens[2], total, joined);
console.log(pair(1, "a"), pair(true, 2.5), pair<string, string>("p", "q"));
class Point { x: number; y: number; constructor(x: number, y: number) { this.x = x; this.y = y; } }
const pts = map(nums, (n) => new Point(n, n * 10));
const ys = map(pts, (p) => p.y);
console.log(reduce(ys, (a, b) => a + b, 0), first(pts).x);
function apply2<T>(f: (x: T) => T, x: T): T {
  return f(f(x));
}
console.log(apply2((s: string) => s + "!", "hi"), apply2((n: number) => n * 3, 7));
function swap<A, B>(a: A, b: B, flip: boolean): string {
  return flip ? `${b}${a}` : `${a}${b}`;
}
function twice<T>(x: T): T[] {
  return [x, x];
}
function last<T>(xs: T[]): T {
  return xs[xs.length - 1];
}
function lastOfTwice<T>(x: T): T {
  return last(twice(x));
}
function count<T>(xs: T[], n: number): number {
  return n === 0 ? xs.length : count(xs, n - 1) + 1;
}
console.log(swap("a", 1, true), lastOfTwice(9), lastOfTwice("s"), count([1, 2], 3), count(["a"], 0));
