// Functions of the language under other names, `console` as a value, and `id<number>`.
{ const { keys } = Object; console.log(keys({ a: 1 })); }
{ const { freeze } = Object; console.log(freeze({ a: 1 })); }
{ const { sqrt } = Math; console.log(sqrt(4)); }
{ const { is } = Object; console.log(is(1, 1)); }
{ const log = console.log; const f = (log: string) => log.length; log(f("abc")); { const { log: say } = console; say("x"); } const o = { log }; o.log("in o", 1); }
{ const { iterator, asyncIterator } = Symbol; const it = { *[iterator]() { yield 1; } }; console.log([...it], typeof asyncIterator); }
{ let log = console.log; log("a"); log = (...a: unknown[]) => console.log("wrapped", ...a); log("b"); }
{ const has = Object.prototype.hasOwnProperty; console.log(has.call({ a: 1 }, "a")); const { hasOwnProperty: h } = Object.prototype; console.log(h.call({ a: 1 }, "b")); const slice = Array.prototype.slice; console.log(slice.call([1, 2, 3], 1)); }
{ const id = <T,>(x: T) => x; const n = id<number>; console.log(n(3) + 1, [1, 2].map(id<number>)); }
class Box1<T> { v: T; constructor(v: T) { this.v = v; } } const NB1 = Box1<number>; const b1 = new NB1(3); console.log(b1.v + 1, b1 instanceof Box1);
{ function pair<A, B>(a: A, b: B): [A, B] { return [a, b]; } const p = pair<string, number>; console.log(p("a", 1), p("b", 2)[1] + 1); }
{ function pick<T>(xs: T[], or?: T): T | undefined { return xs[0] ?? or; } const f = pick<string>; console.log(f(["q"]), f([], "z"), f([])); }
{ function join<T>(sep: string, ...xs: T[]): string { return xs.join(sep); } const j = join<number>; console.log(j("-", 1, 2, 3)); }
{ const eq = <T,>(a: T, b: T): boolean => a === b; const o = { num: eq<number>, str: eq<string> }; console.log(o.num(1, 1), o.str("a", "b")); }
{ const mk = Map<string, number>; const m = new mk(); m.set("a", 1); console.log(m); const st = new Set<number>([1]); console.log(st); }
{ function wrap<T>(x: T): { v: T } { return { v: x }; } const run = (f: (x: number) => { v: number }) => f(2).v; console.log(run(wrap<number>), run(wrap)); }
class Box2<T> { v: T; constructor(v: T) { this.v = v; } } const NB2 = Box2; const b2 = new NB2(3); console.log(b2.v + 1);
class Box3 { v = 1; } const NB3 = Box3; const b3 = new NB3(); console.log(b3.v + 1, b3 instanceof NB3);
{ const mk = Map; const m = new mk<string, number>(); m.set("a", 1); console.log(m); }
{ const o = { log: console.log }; o.log("a", 1, [2]); }
{ const o = { log: console.log, warn: console.warn }; const say = (l: typeof o) => l.log("x"); say(o); }
{ interface Logger { log(...a: unknown[]): void } const l: Logger = console; l.log("a", 1); }
{ interface Logger { log(...a: unknown[]): void; error(m: string): void } const run = (l: Logger = console) => l.log("a", 1); run(); run({ log: (...a) => console.log("own", ...a), error() {} }); }
{ class Svc { log: { info(m: string): void; warn(m: string, x?: number): void }; constructor(o: { logger?: { info(m: string): void; warn(m: string, x?: number): void } } = {}) { this.log = o.logger ?? console; } run() { this.log.info("run"); } } new Svc().run(); new Svc({ logger: console }).run(); }
{ const c = console; c.log("x"); const make = (l: Pick<Console, "log">) => l.log("y"); make(console); }
{ const say = true ? console.log : (m: string) => {}; say("s"); let out: (m: string) => void = () => {}; out = console.log; out("z"); ["a", "b"].forEach(console.log); [1, 2].map(String).forEach((x) => console.log(x)); }
class A4 { static n = 1; static make() { return new A4(); } x = 2; } const B4 = A4; B4.n++; console.log(A4.n, B4.make().x, new B4() instanceof A4); class C4 extends B4 { y = 3; } console.log(new C4());
{ const on = new Map<string, (...a: unknown[]) => void>([["a", console.log], ["b", (...a) => console.log(a.length)]]); on.get("a")!(1, "x"); on.get("b")!(1, "x"); }
{ const log = console.log; const f = (log: string) => log.length; log(f("abc"), 1); [1].forEach(log); const g = (h: (m: string) => void) => h("q"); g(log); const o: { w?: (m: string, n: number) => void } = { w: log }; o.w?.("a", 2); }
{ let out = console.log; if (Math.random() > 2) out = () => {}; out("a", 1); out("b"); }
{ class L implements Pick<Console, "log" | "error"> { lines: string[] = []; log(...a: unknown[]) { this.lines.push(a.join(" ")); } error(...a: unknown[]) { this.log("E", ...a); } } const l = new L(); const use = (c: Pick<Console, "log" | "error">) => { c.log("a", 1); c.error("b"); }; use(l); use(console); console.log(l.lines); }
{ const abs = Math.abs; console.log(abs(-1), [3, -4].map(abs)); const m = Math.max; console.log(m(1, 2)); }
{ const log = console.log; log("hi", 1); const { log: l2 } = console; l2("x"); }
{ const keys = Object.keys; console.log(keys({ a: 1 })); const st = JSON.stringify; console.log(st([1])); }
{ class P { x = 2; norm(k: number) { return this.x * k; } } const p = new P(); const f = p.norm.bind(p); console.log(f(3)); }
{ class P { x = 2; norm(k: number) { return this.x * k; } } const p = new P(); console.log([1, 2].map(p.norm.bind(p))); const o = { run: p.norm.bind(p) }; console.log(o.run(4)); }
{ const { sqrt, PI } = Math; console.log(sqrt(16), PI > 3); }
{ const now = Date.now; console.log(now() > 0, typeof performance.now()); const rnd = Math.random; console.log(rnd() < 1); }
{ const from = Array.from; const isA = Array.isArray; console.log(isA([])); }
{ const o = { get "a-b"() { return 1; }, set "a-b"(v: number) { console.log("set", v); } }; o["a-b"] = 3; console.log(o["a-b"]); }
{ function f(x: number) { const { floor } = Math; return floor(x); } function g(x: number) { const { floor, max: hi } = Math; return hi(floor(x), 3); } console.log(f(1.5), g(2.5)); const h = (floor: number) => floor + 1; console.log(h(1)); }
{ function f(o: object) { const keys = Object.keys; return keys(o).length; } class K { keys() { const { keys } = Object; return keys({ a: 1 }).map((k) => { const keys = k + "!"; return keys; }); } } console.log(f({ a: 1 }), new K().keys()); }
{ interface A { log: string[]; keys(): number; readonly floor?: number } { const { log } = console; const a: A = { log: ["x"], keys: () => 1 }; log(a.log, a.keys()); } { const { log } = console; const { keys } = Object; type B = { log: number; keys: string }; const b: B = { log: 1, keys: "k" }; log(b.log, b.keys, keys(b), b); } const f = () => { const { keys } = Object; const { log } = console; interface C { keys: number; log(x: number): void } const c: C = { keys: 2, log: (x) => log(x) }; c.log(c.keys); log(keys(c).length); }; f(); }
{ class Q { log = 1; keys() { return this.log; } } const { log } = console; const { keys } = Object; const q = new Q(); log(q.log, q.keys(), keys(q)); const { log: l } = q; log(l); }
export {};
