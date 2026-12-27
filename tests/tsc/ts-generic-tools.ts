type Middleware = <S>(next: (s: S) => S) => (s: S) => S; const log: string[] = []; const logger: Middleware = (next) => (s) => { log.push("in"); const r = next(s); log.push("out"); return r; };
console.log(logger((n: number) => n + 1)(1), logger((s: string) => s + "!")("a"), log);
const memo = <A extends string | number, R>(f: (a: A) => R): ((a: A) => R) => { const m = new Map<A, R>(); return (a) => { if (!m.has(a)) m.set(a, f(a)); return m.get(a)!; }; }; const tools = { memo, id: named }; function named<T>(x: T): T { return x; }
let calls = 0; const sq = tools.memo((x: number) => { calls++; return x * x; }); console.log(sq(3), sq(3), calls, tools.id("t"));
function make() { return { wrap<T>(x: T): { x: T } { return { x }; }, pair: <A, B>(a: A, b: B): [A, B] => [a, b] }; } const m = make(); console.log(m.wrap(1).x + 1, m.wrap("a"), m.pair(1, "b"));
