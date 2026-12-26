interface Ob { a: number; b?: string }
const full = (o: Ob | number): Required<Ob> => ({ b: "default", ...(typeof o === "number" ? { a: o } : o) });
console.log(full({ a: 1, b: "mine" }), full(2), full({ a: 3 }));
const c = (yes: boolean, o: Ob) => ({ b: "d", ...(yes ? { a: 9 } : o) }); console.log(c(true, { a: 1, b: "m" }), c(false, { a: 1, b: "m" }));
