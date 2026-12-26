function pick<T, K extends keyof T>(o: T, ks: K[]): Pick<T, K> { const out = {} as Pick<T, K>; for (const k of ks) out[k] = o[k]; return out; }
const r = pick({ a: 1, b: "x", c: true }, ["a", "c"]); console.log(r); console.log(r.a + 1, r.c);
function omit<T extends object, K extends keyof T>(o: T, ks: readonly K[]): Omit<T, K> { const out = { ...o }; for (const k of ks) delete out[k]; return out; }
console.log(omit({ a: 1, b: "x", c: true }, ["a"]).b);
