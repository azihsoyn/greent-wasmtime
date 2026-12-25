// Objects that get and lose properties, or are read by keys.
const p = { x: 1, y: 2 }; p.z = 3; console.log(p, p.z);
const q = { x: 1, y: 2 }; delete q.x; console.log(q, "x" in q, q.x);
const r = { a: 1, b: "s" }; for (const k in r) console.log(k, r[k]); r["c"] = 5; console.log(r, Object.keys(r));
const o1 = { a: 1 }; const m = new Map(); m.set("k", o1); m.get("k").extra = true; console.log(o1, o1.a);
const o2 = { a: 1 }; const list = [o2]; list[0].a = "text"; console.log(o2.a, list);
function change(o) { o.n = "now text"; } const o3 = { n: 1 }; change(o3); console.log(o3.n, typeof o3.n);
const hidden = { v: 1 }; const box = [1, hidden]; box[1].v = null; console.log(hidden.v, hidden);
const f1 = { v: 1 }; Object.assign(f1, { w: 2 }); console.log(f1); const f2 = Object.assign({}, f1, { v: 9 }); console.log(f2, f1);
const s1 = { a: 1, b: 2 }; const s2 = { ...s1, b: 3, c: 4 }; console.log(s1, s2); s2.a = "x"; console.log(s1.a, s2.a);
const fr = Object.freeze({ a: 1, b: [1, 2] }); console.log(fr.a, fr.b);
const e = {}; console.log(e, e.nothing, Object.keys(e).length); e.k = 1; console.log(e);
const e2 = {}; console.log(e2.hasOwnProperty("a"), JSON.stringify(e2));
const h = { a: 1, b: undefined }; console.log(h.hasOwnProperty("a"), h.hasOwnProperty("c"), "b" in h, h.b, h.c, h?.c?.d, JSON.stringify(h));
const n1 = { deep: { deeper: { v: 1 } } }; n1.deep.deeper.v++; n1.deep.deeper.w = 2; console.log(JSON.stringify(n1), n1.deep.deeper.v);
const g = { "with space": 1, 5: "five", ["comp" + 1]: 2 }; console.log(g, g["with space"], g[5], g.comp1);
const t = { "with-dash": 1, ok: 2 }; console.log(t["with-dash"] + t.ok, t);
const either = Math.floor(1.5) === 1 ? { kind: "a", x: 1 } : { kind: "b", y: 2 }; console.log(either.kind, either.x, either.y, either);
const same = [{ x: 1, y: 2 }, { y: 3, x: 4 }]; console.log(same.map(v => v.x + v.y), same);
const mixed = { v: 1 }; mixed.v = "s"; mixed.v += 1; console.log(mixed.v); const cnt = { n: 0 }; cnt.n++; cnt.n += 2; cnt["n"]--; console.log(cnt.n, cnt);
console.log(Object.entries({ a: 1, b: "x" }), Object.values({ p: 1, q: 2 }), typeof { a: 1 }, String({ a: 1 }), `${{ a: 1 }}`, { a: 1 } + "");
const big = { n: 2147483647 }; big.n++; console.log(big.n, { z: -0 }.z, [{ z: -0 }]); let nul = { a: 1 }; nul = null; console.log(nul, nul?.a);
try { nul.a; } catch (err) { console.log(err instanceof TypeError, err.message); } try { h.c.d; } catch (err) { console.log(err.message); }
// Dictionaries, wherever they are made.
{ const x = 1 ? { a: 1 } : null; x.b = 2; const y = null || { a: 1 }; y.b = 2; const z = [{ a: 1 }, [{ b: 1 }]]; z[0].b = 2; z[1][0].c = 1; console.log(x, y, z); }
{ const m = new Map([["a", { a: 1 }]]); m.get("a").b = 2; const s = [1].map(() => ({ q: 1 })); s[0].z = 1; const g = () => ({ a: 1 }); const x = g(); x.b = 2; console.log(m, s, x); }
{ const counts = {}; for (const w of "a b a c a".split(" ")) counts[w] = (counts[w] || 0) + 1; console.log(counts, Object.assign({}, counts, { b: 9 })); }
