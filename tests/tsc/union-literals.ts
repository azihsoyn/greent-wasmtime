// Object literals whose place in a union depends on a value.
type Op = { k: "add" | "sub"; a: number; b: number } | { k: "mul"; a: number; b: number } | { k: "neg"; a: number } | { k: "id"; a: number };
let n = 0; function next(): number { return ++n; }
function f(o: Op): string { if (o.k === "mul") return `${o.a}*${o.b}`; if (o.k === "add" || o.k === "sub") return `${o.a}${o.k}${o.b}`; if (o.k === "neg") return "-" + o.a; return "" + o.a; }
for (const k of ["add", "sub", "mul"] as ("add" | "sub" | "mul")[]) { const o: Op = { k, a: next(), b: next() }; console.log(f(o), o); }
for (const k of ["neg", "id"] as const) console.log(f({ k, a: next() }));
const list: Op[] = []; list.push({ k: n > 3 ? "mul" : "add", a: 1, b: 2 }); console.log(f(list[0]));
function up(o: Op): Op { switch (o.k) { case "mul": return { ...o, b: o.b + 1 }; case "neg": return { ...o, a: 9 }; default: return { ...o, a: o.a + 1 }; } }
for (const o of [{ k: "mul", a: 1, b: 2 }, { k: "neg", a: 3 }, { k: "sub", a: 1, b: 2 }, { k: "id", a: 5 }] as Op[]) console.log(f(up(o)), up(o));
type R = { ok: true; v: number } | { ok: false; e: string }; const g = (b: boolean): R => b ? { ok: b, v: 1 } : { ok: false, e: "x" }; console.log(g(true), g(false));
