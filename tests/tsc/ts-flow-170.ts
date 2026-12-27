{ type P = { n: string }; const w: P | false = { n: "w" }; const xs = [w as P, true]; console.log(xs.map((x) => (x ? (x === true ? "yes" : x.n) : "no")), w ? w.n : "-"); }
{ type P = { n: string }; const w: P | false = { n: "w" }; const f = (k: number) => { if (k > 0) return { n: "k" } as P; return k === 0; }; const r = f(0); console.log(r ? (r === true ? "yes" : r.n) : "no", w ? w.n : "-"); }
{ type Or<T> = T | false; type P = { n: string }; const a: Or<string | boolean> = [true, "x"][0]; console.log(a ? `on ${a}` : "off"); const b: Or<P> = { n: "b" }; console.log(b ? b.n : "-"); }
{ type P = { n: string }; const w: P | false = { n: "w" }; const b = Math.random() < 2; const y = b || (w as P); console.log(y ? (y === true ? "yes" : y.n) : "no", w ? w.n : "-"); }
{ type P = { n: string }; const w: P | false = { n: "w" }; const m = new Map([["a", w as P | boolean], ["b", true]]); const v = m.get("b"); console.log(v ? (v === true ? "yes" : v.n) : "no", w ? w.n : "-"); }
{ type P = { n: string }; const w: P | false = { n: "w" }; const g = <T,>(x: T, d: P) => [x, d]; for (const x of g(true, { n: "d" })) console.log(x ? (x === true ? "yes" : x.n) : "no"); console.log(w ? w.n : "-"); }
