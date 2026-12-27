// A table with generic functions, whose name other variables have too.
class Box<A> { of: A; constructor(of: A) { this.of = of; } }
const t = { n: () => 1, box: <A,>(of: A) => new Box(of), pair: <A, B>(a: A, b: B): [A, B] => [a, b] };
type Named = { t: string }; type F = (t: number) => void; type N = typeof t.n;
const x: Named = { t: "a" }; const f: F = () => {}; const u: N = () => 2; f(1);
const sum = (xs: number[]) => { let s = t.n(); for (const t of xs) s += t; { const t = 5; s += t; } return s; };
const twice = (t: string) => t + t;
const caught = () => { try { throw 1; } catch (t) { return [t, u()]; } };
const taken = () => { const { t } = { t: 9 }; return t; };
const picked = () => { switch (t.n()) { case 1: const t = 3; return t; } return 0; };
console.log(x, sum([1, 2]), twice("x"), caught(), taken(), t.box("a").of.length, t.box([1]).of, t.pair(1, "b"));
const record = (b: boolean) => { const was = b ? ({ a: 1 } as Record<string, unknown>) : {}; return (was as Record<string, unknown>).a; };
console.log(record(true), record(false));
