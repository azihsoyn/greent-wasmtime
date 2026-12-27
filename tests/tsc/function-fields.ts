// Functions with fields of their own.
type Named = { (x: number): number; label: string };
const inc = ((x: number) => x + 1) as Named;
inc.label = "inc";
console.log(inc(1), inc.label, typeof inc, [1, 2].map(inc));

type Cached = ((x: number) => number) & { cache: Map<number, number>; reset?: () => void };
function memo(f: (x: number) => number): Cached {
  const cache = new Map<number, number>();
  const g = (x: number) => {
    let r = cache.get(x);
    if (r === undefined) {
      r = f(x);
      cache.set(x, r);
    }
    return r;
  };
  return Object.assign(g, { cache });
}
const square = memo((x) => x * x);
console.log(square(3), square(3), square.cache.size, square.cache);
const holder = { square };
console.log(holder.square(4), square.cache.size, square.reset === undefined);

interface Plugin {
  (s: string): string;
  order: number;
  title?: string;
}
const upper: Plugin = Object.assign((s: string) => s.toUpperCase(), { order: 2 });
const loud: Plugin = Object.assign((s: string) => s + "!", { order: 1, title: "loud" });
const plugins: Plugin[] = [upper, loud];
plugins.sort((a, b) => a.order - b.order);
console.log(plugins.reduce((s, p) => p(s), "hi"), plugins.map((p) => p.title ?? "-"));
const run = (f: (s: string) => string) => f("q");
console.log(run(upper), run(loud));
function first(ps: Plugin[], least: number): Plugin | undefined {
  return ps.find((p) => p.order >= least);
}
const found = first(plugins, 2);
console.log(found?.("z"), first(plugins, 3)?.("z"));
if (found) console.log(found("w"), found.order);
const something: unknown = upper;
console.log(typeof something, typeof something === "object", typeof something === "function");

// How they are shown.
const both = Object.assign((a: number) => a, { b: 1 });
console.log(both, [both]);
console.log(Object.keys(both), JSON.stringify({ both, c: 2 }), JSON.stringify([both]));

// Fields given to a function by its name.
function count(): number {
  count.n++;
  return count.n;
}
count.n = 0;
count();
count();
console.log(count.n);
const tag = (s: string) => tag.before + s;
tag.before = "<";
console.log(tag("a"));
count.n = 2 ** 31;
console.log(count(), count.n);
