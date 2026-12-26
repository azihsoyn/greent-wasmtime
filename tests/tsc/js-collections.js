{ class M extends Map { inc(k) { this.set(k, (this.get(k) ?? 0) + 1); return this; } } const m = new M(); m.inc("a").inc("a").inc("b"); console.log(m.get("a"), m.size, m instanceof Map, m); }
{ class D extends Map { constructor(f) { super(); this.f = f; } get(k) { if (!this.has(k)) this.set(k, this.f()); return super.get(k); } } const d = new D(() => []); d.get("x").push(1); console.log(d.get("x"), [...d.keys()]); }
{ class S2 extends Set { addAll(...xs) { for (const x of xs) this.add(x); return this; } } const s = new S2([1]); s.addAll(2, 2, 3); console.log(s.size, [...s], s); }
{ class E2 extends Error { constructor(m) { super(m); this.name = "E2"; this.code = 5; } } try { throw new E2("x"); } catch (e) { console.log(e.name, e.message, e.code, e instanceof Error); } }
{ console.log(Object.keys(new Map([[1, 2]])), JSON.stringify(new Map([[1, 2]])), { ...new Set([1]) }); }
{ class C extends Map { constructor(e) { super(e); this.table = 7; this.name = "n"; } pack() { return "p"; } } const c = new C([["a", 1]]); console.log(c, c.pack(), JSON.stringify(c), Object.keys(c), [...c], new C([]), String(c)); for (const [k, v] of c) console.log(k, v); const f = (x) => { for (const y of x) console.log(y); }; f(c); f([1]); }
{ class D extends Map { get(k) { return 5; } } console.log(new D().get(1)); }
{ class D extends Map { get(k) { return super.get(k); } } console.log(new D().get(1)); }
{ class D extends Map { set(k, v) { console.log("set", k); return super.set(k, v); } } console.log(new D().set(1, 2).size); }
{ class D extends Map { has(k) { return true; } delete(k) { return super.delete(k); } clear() { super.clear(); } } const d = new D(); d.clear(); console.log(d.has(1), d.delete(1)); }
{ class D extends Set { add(v) { if (this.has(v)) console.log("again", v); return super.add(v); } } const d = new D([1]); d.add(1); console.log(d.size); }
{ class D extends Map { get size() { return 9; } } console.log(new D().size); }
{ class D extends Map { get(k) { return this.has(k) ? super.get(k) : 0; } } class E extends D { get(k) { return super.get(k) + 1; } set(k, v) { super.set(k, v * 2); return this; } } const e = new E(); e.set("a", 4).set("b", 1); const f = (m) => m.get("a"); console.log(e.get("a"), e.get("z"), f(e), f(new Map([["a", "q"]])), e); }
{ class LRU extends Map { constructor(n) { super(); this.n = n; } set(k, v) { if (this.has(k)) this.delete(k); super.set(k, v); if (this.size > this.n) this.delete(this.keys().next().value); return this; } } const l = new LRU(2); l.set(1, 1).set(2, 2).set(1, 3).set(3, 4); console.log([...l], l); }
