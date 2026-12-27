const show = (...a) => { try { console.log(JSON.stringify(...a)); } catch (e) { console.log(e.name, e.message); } };
let all = ""; for (let i = 0; i < 300; i++) all += String.fromCharCode(i); show(all); show("\ud83d\ude00 \ud83d x \ude00\ud83d"); show("\ud800"); show("");
show([]); show({}); show([[], {}], null, 2); show({ a: undefined, b: () => 1, c: Symbol("x"), d: [undefined, () => 1] }); show(undefined); show(() => 1); show(null);
show([0, -0, 1, -1, 2147483647, -2147483648, 2147483648, 4294967296, 1.5, -1e21, 1e21, 1e-7, NaN, Infinity, 123456789012, 9007199254740991]);
show({ a: 1, b: [1, { c: 2 }], d: "x" }, null, "--"); show({ a: 1, b: [1, { c: 2 }], d: "x" }, ["a", "b"], 1); show({ a: 1, b: [1, { c: 2 }] }, (k, v) => (typeof v === "number" ? v * 2 : v), 3);
const c = { a: 1 }; c.self = c; show(c); show([c]); show({ after: 1 });
show({ d: new Date(0), t: { toJSON(k) { return JSON.stringify({ k, n: [1, 2] }); } }, u: { toJSON() { return undefined; } }, z: 1 });
show([{ toJSON() { return undefined; } }, { toJSON() { throw new Error("no"); } }]); show(new Map([[1, 2]])); show({ m: new Set([1]), e: new Error("x") });
class P { constructor() { this.x = 1; this["a\"b"] = 2; } get y() { return 3; } } show(new P()); show([new P()], null, 40); show({ a: { b: undefined }, c: [[undefined]] }, null, 4);
show({ a: 1, b: undefined, c: 3 }); show({ a: undefined, b: undefined }, null, 2); let deep = []; for (let i = 0; i < 100; i++) deep = [deep, i]; show(deep); show(Object.create(null)); show("a".repeat(5000)); show("\"".repeat(500)); show(["\n".repeat(300), "b"]);
class N1 { constructor() { this.kids = []; } } { const n = new N1(), m = new N1(); n.kids.push(1, m); m.kids.push(n); show(n); show({ x: n }, null, 2); }
{ const a = {}, b = { a }, c = { b }, d = { c }, e = { d }, f = { e }; a.f = f; show(a); show(c); const l = []; l.push(l); show(l); const p = { q: {} }; p.q.p = p; show(p); a.f = { c }; show(a); }
{
const o = { a: 1 }; o.toJSON = () => 7; console.log(JSON.stringify([o])); const t = {}; t["to" + "JSON"] = () => 8; t.b = 1; console.log(JSON.stringify(t));
}
{
const p = { toJSON() { return "from p"; } }; const c = Object.create(p); c.x = 1; console.log(JSON.stringify(c), JSON.stringify([c]));
}
{
class A { constructor() { this.x = 1; } } A.prototype.toJSON = function () { return this.x + 1; }; class B extends A {} console.log(JSON.stringify([new A(), new B()]));
}
{
class A { constructor() { this.x = 1; } } const a = new A(); a.toJSON = () => "own"; console.log(JSON.stringify([a, new A()])); function F() { this.y = 2; } F.prototype.toJSON = function () { return { y: this.y, f: 1 }; }; console.log(JSON.stringify({ f: new F() }));
}
{
const o = { toJSON: 5, a: 1 }; console.log(JSON.stringify(o)); const big = {}; for (let i = 0; i < 20; i++) big["k" + i] = i; big.toJSON = () => "big"; console.log(JSON.stringify([big])); const g = { get x() { return 3; }, y: 1 }; console.log(JSON.stringify([g])); class G { get z() { return 1; } constructor() { this.q = 2; } } console.log(JSON.stringify(new G()));
}
{
const o = {}; Object.defineProperty(o, "h", { value: 1, enumerable: false }); o.v = 2; console.log(JSON.stringify([o])); const s = { [Symbol.iterator]: 1, a: 1 }; console.log(JSON.stringify([s])); console.log(JSON.stringify([1])); class P { #h = 1; s = "x"; static t = 1; } console.log(JSON.stringify([new P(), null, NaN, -0, Infinity, [undefined, () => 1, Symbol("a")]]), JSON.stringify(undefined), JSON.stringify(() => 1));
}
{
const p = { toJSON() { return "from p"; }, m() { return 1; } }; const c = Object.create(p); c.x = 1; console.log(c.m(), typeof c.toJSON, JSON.stringify(c, null, 1));
}
{
const seen = []; const x = new Proxy({ a: 1, b: { c: 2 } }, { get(t, k) { seen.push(String(k)); return t[k]; } }); console.log(JSON.stringify(x), JSON.stringify([x]), seen.join()); class T { constructor() { this.n = 0; } toJSON() { this.n++; return this; } } const t = new T(); console.log(JSON.stringify(t), t.n);
}
{
class T { constructor() { this.d = new Date(5); } toJSON() { return { d: this.d, u: new URL("http://a.b/c") }; } } console.log(JSON.stringify([new T(), new Date(NaN), Buffer.from("a")]), JSON.stringify(new T(), null, 1));
}
