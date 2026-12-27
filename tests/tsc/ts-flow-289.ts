// Casts as the target of an assignment, `++` and `--`.
const t: Record<string, unknown> = { n: 1, s: "a" };
const before = (t["n"] as number)++;
const after = --(t["n"] as number);
(t.n as number) *= 5;
(t["s"] as string) += "b";
console.log(before, after, t);

const o: { n: number | string } = { n: 1 };
(o.n as number) += 2;
(o.n as number)++;
console.log(o);
(o.n as string) = "x";
console.log(o);

let v: unknown = 1;
(v as number) += 2147483647;
(v as number)++;
console.log(v, (v as number)--, v);

const xs: unknown[] = [1, 2];
for (let i = 0; i < 2; i++) (xs[i] as number) **= 2;
console.log(xs);

class Counter {
  readonly seen: Record<string, unknown> = {};
  add(key: string) {
    this.seen[key] ??= 0;
    return ++(this.seen[key] as number);
  }
}
const c = new Counter();
c.add("a");
console.log(c.add("a"), c.add("b"), c.seen);
let zero: unknown = 0;
(zero as number) *= -1;
console.log(Object.is(zero, -0));
