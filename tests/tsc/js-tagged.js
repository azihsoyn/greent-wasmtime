// Objects of several shapes in one place.
function area(s) { switch (s.kind) { case "circle": return 3 * s.r * s.r; case "rect": return s.w * s.h; default: return s.size; } }
const shapes = [{ kind: "circle", r: 2 }, { kind: "rect", w: 3, h: 4 }, { kind: "other" }]; for (const s of shapes) console.log(s.kind, area(s), s.r, s.w === undefined);
function run(e) { switch (e.kind) { case "num": return e.value; case "name": return 3; default: { const a = run(e.l), b = run(e.r); return e.op === "+" ? a + b : a * b; } } }
const num = value => ({ kind: "num", value }), bin = (op, l, r) => ({ kind: "bin", op, l, r }); const tree = bin("+", num(2), bin("*", { kind: "name", name: "x" }, num(5))); console.log(run(tree), tree, tree.l.value, tree.r.op, tree.l.nothing);
const m = Math.floor(2.5) === 2 ? { a: 1, b: "t" } : { a: "s", c: null }; console.log(m.a, m.b, m.c, m, typeof m.a, "b" in m, "c" in m, Object.keys(m), JSON.stringify(m), m.hasOwnProperty("a"));
let v = { t: 1, n: 5 }; if (v.n) v = { t: 2, s: "x" }; v.t++; v.t += 2; console.log(v.t, v.n, v.s, v); v.t = "text"; console.log(v.t); const { t, n = 7, s } = v; console.log(t, n, s);
let w = { a: 1 }; if (w.a) w = { a: 1, b: 2 }; w.c = 3; console.log(w, Object.keys(w)); let z = { a: 1 }; if (z.a) z = { b: 2 }; z["k" + 1] = 4; delete z.b; console.log(z);
let q = null; for (const x of [1, 2, 3]) q = x % 2 ? { odd: x, prev: q } : { even: x, prev: q }; let c = 0; for (let i = q; i !== null; i = i.prev) c += (i.odd || 0) * 10 + (i.even || 0); console.log(c, q.prev.prev.prev, q.prev.even);
try { const e = tree.l.l; e.kind; } catch (err) { console.log(err.message); } try { q.prev.prev.prev.odd; } catch (err) { console.log(err.message); }
const evs = []; evs.push({ type: "add", n: 1 }, { type: "set", v: { deep: true } }, { type: "end" }); let total = 0; for (const e of evs) { if (e.type === "add") total += e.n; else if (e.type === "set") console.log(e.v.deep, e.v); } console.log(total, evs);
class P { constructor(o) { this.o = o; } get() { return this.o.x || this.o.y; } } console.log(new P({ x: 1 }).get(), new P({ y: 2, z: 3 }).get(), new P({ x: 0 }).get());
const mix = [{ a: 1 }, 5, "s", { b: 2 }, null]; for (const x of mix) console.log(x && x.a, x === null ? "null" : typeof x); const many = [{ a: 1 }, { b: 1 }, { c: 1 }, { d: 1 }, { e: 1 }, { f: 1 }, { g: 1 }, { h: 1 }, { i: 1 }, { j: 1 }]; console.log(many.map(o => o.c || o.j || 0));
