const id = <T>(x: T): T => x; const o = { id, n: 1 }; console.log(o.id(2), o.id("a"), o); console.log(typeof o.id, Object.keys(o), JSON.stringify(o));
interface P { v: number; get<T>(x: T): T } const p: P = { v: 1, get: (x) => x }; console.log(p.get(1), p.get("s"), p, Object.keys(p), JSON.stringify(p)); const u: unknown = o.id; console.log(typeof u, `${typeof p.v}`);
