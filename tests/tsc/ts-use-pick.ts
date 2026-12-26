const pick = <T extends object, K extends keyof T>(o: T, ...ks: K[]): Pick<T, K> => Object.fromEntries(ks.map((k) => [k, o[k]])) as Pick<T, K>;
const r = pick({ a: 1, b: "x", c: true }, "a", "c"); console.log(r); console.log(r.a + 1, r.c);
