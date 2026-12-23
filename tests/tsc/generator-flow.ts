class Tree {
  left: Tree | null = null; right: Tree | null = null;
  value: number;
  constructor(v: number) { this.value = v; }
  add(v: number): void {
    if (v < this.value) { if (this.left) this.left.add(v); else this.left = new Tree(v); }
    else { if (this.right) this.right.add(v); else this.right = new Tree(v); }
  }
  *[Symbol.iterator](): Generator<number> {
    if (this.left) yield* this.left;
    yield this.value;
    if (this.right) yield* this.right;
  }
  *pairs() {
    let last = -1;
    for (const x of this) { if (last >= 0) yield [last, x] as [number, number]; last = x; }
  }
}
const t = new Tree(5);
for (const v of [3, 8, 1, 4, 9, 7]) t.add(v);
console.log([...t].join(" "));
for (const [a, b] of t.pairs()) console.log(a, b);
function* sw(n: number) {
  switch (n) {
    case 0: yield "zero";
    case 1: yield "one"; break;
    case 2: { const s = "two"; yield s; yield s + s; }
    default: yield "more";
  }
  yield "end";
}
for (let i = 0; i < 4; i++) console.log([...sw(i)].join());
function* mixed(xs: number[]) {
  outer: for (const x of xs) {
    for (let j = 0; j < 3; j++) {
      if (j === x) continue outer;
      if (x === 9) break outer;
      yield x * 10 + j;
    }
  }
  const all = [yield -1, yield -2];
  yield all.length;
  const v = (yield 100) || (yield 200);
  return v;
}
console.log([...mixed([1, 2, 5, 9, 4])].join());
function* gen<T>(xs: T[]): Generator<T> { for (const x of xs) yield x; }
console.log([...gen(["a", "b"])].join(), [...gen([1, 2])].join());
const e = (function* () { yield 1; yield "b"; yield true; })();
for (const x of e) console.log(x);
