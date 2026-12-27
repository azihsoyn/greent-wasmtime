// Parser combinators.
type Res<T> = { ok: true; value: T; rest: string } | { ok: false; at: number }; type Parser<T> = (s: string) => Res<T>;
const re = (r: RegExp): Parser<string> => (s) => { const m = r.exec(s); return m && m.index === 0 ? { ok: true, value: m[0], rest: s.slice(m[0].length) } : { ok: false, at: s.length }; };
const map = <A, B>(p: Parser<A>, f: (a: A) => B): Parser<B> => (s) => { const r = p(s); return r.ok ? { ...r, value: f(r.value) } : r; };
const seq = <T extends unknown[]>(...ps: { [K in keyof T]: Parser<T[K]> }): Parser<T> => (s) => { const out: unknown[] = []; for (const p of ps) { const r = p(s); if (!r.ok) return r; out.push(r.value); s = r.rest; } return { ok: true, value: out as T, rest: s }; };
const alt = <T,>(...ps: Parser<T>[]): Parser<T> => (s) => { let far = Infinity; for (const p of ps) { const r = p(s); if (r.ok) return r; far = Math.min(far, r.at); } return { ok: false, at: far }; };
const many = <T,>(p: Parser<T>): Parser<T[]> => (s) => { const value: T[] = []; for (;;) { const r = p(s); if (!r.ok) return { ok: true, value, rest: s }; value.push(r.value); s = r.rest; } }; const lazy = <T,>(f: () => Parser<T>): Parser<T> => (s) => f()(s);
const tok = (r: RegExp) => map(re(new RegExp(`\\s*(?:${r.source})`)), (s) => s.trim()); const num = map(tok(/\d+(\.\d+)?/), Number);
const expr: Parser<number> = lazy(() => map(seq<[number, [string, number][]]>(term, many(seq<[string, number]>(tok(/[+-]/), term))), ([a, r]) => r.reduce((x, [o, y]) => (o === "+" ? x + y : x - y), a)));
const atom: Parser<number> = alt(num, map(seq<[string, number, string]>(tok(/\(/), expr, tok(/\)/)), ([, x]) => x)); const term: Parser<number> = map(seq<[number, [string, number][]]>(atom, many(seq<[string, number]>(tok(/[*/]/), atom))), ([a, r]) => r.reduce((x, [o, y]) => (o === "*" ? x * y : x / y), a));
for (const s of ["1 + 2 * 3", "(1+2)*3 - 4/2", "2 *", "(1", "7 7"]) { const r = expr(s); console.log(s, "=>", r.ok ? [r.value, r.rest] : r); }
