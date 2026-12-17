// Closures: arrow functions and function expressions as values, capturing
// variables (shared with the function that declares them) and `this`.
function makeCounter(start: number): () => number {
  let n = start;
  return () => {
    n = n + 1;
    return n;
  };
}
function apply(f: (x: number) => number, x: number): number {
  return f(x);
}
function twice(x: number): number {
  return x * 2;
}
const c = makeCounter(10);
c();
c();
console.log(c(), makeCounter(0)());
const add = (a: number, b: number) => a + b;
console.log(add(2, 3), apply((x) => x * x, 7), apply(twice, 21), apply(function (y: number): number { return y - 1; }, 5));
let total = 0;
const fs: ((x: number) => number)[] = [];
for (let i = 0; i < 4; i++) {
  const k = i * 10;
  fs.push((x) => x + k);
}
for (let i = 0; i < fs.length; i++) total += fs[i](i);
console.log(total);
class Box {
  v: number;
  cb: (x: number) => number;
  constructor(v: number) {
    this.v = v;
    this.cb = (x) => x + this.v;
  }
  adder(): (x: number) => number {
    return (x) => x * this.v;
  }
}
const b = new Box(3);
b.v = 5;
console.log(b.cb(1), b.adder()(4));
const greet = (name: string) => `hi ${name}!`;
console.log(greet("ayu"), [1, 2, 3].length);
function compose(f: (x: number) => number, g: (x: number) => number): (x: number) => number {
  return (x) => f(g(x));
}
console.log(compose((x) => x + 1, (x) => x * 3)(5));
// Two levels: the inner closure reaches the outer function's variable.
function outer(): number {
  let a = 1;
  const mid = (b: number) => {
    const inner = (c: number) => {
      a = a + b + c;
      return a;
    };
    return inner(100);
  };
  mid(10);
  a = a * 2;
  return mid(1000) + a;
}
console.log(outer());
// A parameter captured and written by the closure.
function acc(sum: number): (x: number) => number {
  return (x) => {
    sum += x;
    return sum;
  };
}
const ac = acc(0.5);
ac(1);
console.log(ac(2.25));
// A block-local variable of the top level.
{
  let hits = 0;
  const hit = (): void => {
    hits++;
  };
  hit();
  hit();
  console.log(hits);
}
// Strings, booleans and objects captured, and a closure stored in an array.
const names: string[] = ["a", "bb", "ccc"];
let longest = "";
const keep = (s: string): void => {
  if (s.length > longest.length) longest = s;
};
for (let i = 0; i < names.length; i++) keep(names[i]);
console.log(longest, longest.length);
