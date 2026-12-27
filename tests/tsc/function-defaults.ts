// Functions with defaults that are called through a value.
const add = (a: number, b: number = 5) => a + b;
let g: (a: number, b?: number) => number;
g = add;
console.log(g(1), g(1, 2), g(1, undefined));
const same = add;
console.log(same(1), same(1, 2));
const o = { add };
console.log(o.add(1), [1, 2].map((x: number) => add(x)));

function join(a: string, sep: string = "-", times: number = 2, on: boolean = true): string {
  return on ? (a + sep).repeat(times) : a;
}
const j = join;
console.log(j("a"), j("a", "+"), j("a", "+", 3), j("a", "+", 3, false), j("a", undefined, 1));

const run = (h: (a: number, b?: number) => number) => h(1);
console.log(run(add), run((a: number, b: number = 7) => a + b), run((a: number) => a));

function last(list: number[], from: number | null = null): number {
  return from === null ? list[list.length - 1] : list[from];
}
const l = last;
console.log(l([1, 2, 3]), l([1, 2, 3], 0), l([1, 2, 3], null));
