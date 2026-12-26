// Types that compute: mapped, conditional, template literal and utility types.
type Getters<T> = { [K in keyof T as `get${Capitalize<string & K>}`]: () => T[K] };
interface P { name: string; age: number } const g: Getters<P> = { getName: () => "ann", getAge: () => 3 }; console.log(g.getName(), g.getAge() + 1);
type DeepPartial<T> = { [K in keyof T]?: T[K] extends object ? DeepPartial<T[K]> : T[K] };
interface Conf { db: { host: string; port: number }; debug: boolean } const base: Conf = { db: { host: "h", port: 1 }, debug: false };
function merge(c: Conf, p: DeepPartial<Conf>): Conf { return { ...c, ...p, db: { ...c.db, ...p.db } }; } console.log(merge(base, { db: { port: 2 } }), merge(base, { debug: true }));
type Awaited_<T> = T extends Promise<infer U> ? U : T; const v: Awaited_<Promise<number>> = 4; console.log(v);
const pick = <T extends object, K extends keyof T>(o: T, ...ks: K[]): Pick<T, K> => Object.fromEntries(ks.map((k) => [k, o[k]])) as Pick<T, K>; console.log(pick({ a: 1, b: "x", c: true }, "a", "c"));
type Without<T, K extends keyof T> = Omit<T, K> & { [P in K]?: never }; const w: Without<P, "age"> = { name: "z" }; console.log(w.name);
type Handler<E extends string> = `on${Capitalize<E>}`; const h: Record<Handler<"click" | "key">, number> = { onClick: 1, onKey: 2 }; console.log(h.onClick + h.onKey);
type Tuple = [first: string, second?: number]; const t: Tuple = ["a"]; console.log(t.length, t[1] ?? "none"); const params: Parameters<typeof merge> = [base, {}]; console.log(merge(...params).debug);
const enumLike = { Up: "UP", Down: "DOWN" } as const; type Dir = (typeof enumLike)[keyof typeof enumLike]; const d: Dir = enumLike.Up; console.log(d, Object.values(enumLike));
function isKey<T extends object>(o: T, k: PropertyKey): k is keyof T { return k in o; } console.log(isKey(base, "db"), isKey(base, "zz"));
const m = new Map<string, Set<number>>(); const addTo = (k: string, n: number) => { const s = m.get(k) ?? m.set(k, new Set()).get(k)!; s.add(n); return s.size; }; console.log(addTo("a", 1), addTo("a", 2), m);
type Json = string | number | boolean | null | Json[] | { [k: string]: Json }; const walk = (j: Json): number => Array.isArray(j) ? j.reduce<number>((n, x) => n + walk(x), 0) : j && typeof j === "object" ? Object.values(j).reduce<number>((n, x) => n + walk(x), 0) : typeof j === "number" ? j : 0; console.log(walk({ a: [1, 2, { b: 3 }], c: "x", d: null }));
