// Function values: call, apply, bind, this, composition, memo, curry.
function greet(this: { name: string }, hi: string, end = "!") { return `${hi} ${this.name}${end}`; }
console.log(greet.call({ name: "a" }, "yo"), greet.apply({ name: "b" }, ["hey", "?"]), greet.bind({ name: "c" })("hi"));
const max = Math.max.apply(null, [1, 5, 3]); console.log(max);
const compose = <T>(...fs: ((x: T) => T)[]) => (x: T) => fs.reduceRight((v, f) => f(v), x); console.log(compose((x: number) => x + 1, (x) => x * 2)(5));
function memo<A extends unknown[], R>(f: (...a: A) => R): (...a: A) => R { const seen = new Map<string, R>(); return (...a) => { const k = JSON.stringify(a); if (!seen.has(k)) seen.set(k, f(...a)); return seen.get(k)!; }; }
let calls = 0; const add = memo((a: number, b: number) => { calls++; return a + b; }); console.log(add(1, 2), add(1, 2), calls);
const curry = <A, B, C>(f: (a: A, b: B) => C) => (a: A) => (b: B) => f(a, b); console.log(curry((a: number, b: string) => b.repeat(a))(3)("ab"));
class Btn { n = 0; constructor() { this.click = this.click.bind(this); } click() { return ++this.n; } } const { click } = new Btn(); click(); console.log(click());
function debounce<F extends (...a: any[]) => void>(f: F, ms: number) { let t: ReturnType<typeof setTimeout> | undefined; return (...a: Parameters<F>) => { clearTimeout(t); t = setTimeout(() => f(...a), ms); }; }
const d = debounce((s: string) => console.log("late", s), 2); d("x"); d("y");
const counter = (() => { let n = 0; return { inc: () => ++n, get value() { return n; } }; })(); counter.inc(); counter.inc(); console.log(counter.value, greet.name, add.length, (() => {}).name);
