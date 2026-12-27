// valueOf and toString that objects get later, and stores in lists.
(function () { const o = { a: 1 }; o.valueOf = () => 4; console.log(o + 1, o * 2, -o, o > 3, o == 4, `${o}`, Number(o), [1, 2, 3, 4, 5][o], Math.max(o, 2)); })();
(function () { const o = { a: 1 }; o.toString = () => "t"; console.log(o + 1, `${o}`, o == "t", String(o), [o, 2] + "", ({ t: 5 })[o]); })();
(function () { const o = { a: 1 }; o.valueOf = function () { return this.a; }; o.toString = function () { return "s" + this.a; }; console.log(o + 1, `${o}`, o < 2); o.a = 7; console.log(o + 1, `${o}`, o.valueOf()); })();
(function () { const o = {}; o[Symbol.toPrimitive] = (how) => how === "number" ? 1 : how; console.log(+o, `${o}`, o + ""); })();
(function () { class M { constructor(n) { this.n = n; } } M.prototype.valueOf = function () { return this.n; }; const a = new M(3), b = new M(4); console.log(a + b, a < b, a * b, `${a}`); })();
(function () { function P(n) { this.n = n; } P.prototype.toString = function () { return "P" + this.n; }; const p = new P(1); console.log(`${p}`, p + "!", String(p), [p, p].join("-")); })();
(function () { class C { constructor() { this.v = 2; this.valueOf = () => 9; } } const c = new C(); console.log(c + 1, c * 2); })();
(function () { const o = { a: 1 }; o.valueOf = () => ({}); o.toString = () => "z"; console.log(o + 1, `${o}`); const q = { b: 1 }; q.c = 2; console.log(q + "", `${q}`); })();
(function () { class L extends Array {} const l = L.of(1, 2, 3); const put = (x, i, v) => { x[i] = v; }; put(l, 0, "a"); put(l, 3, 4); put(l, "1", 5); l[2] += 1; put([1], 0, 2); console.log(l, l.length); class K extends L {} const k = K.of(1, 2); k[0] = 9; put(k, 1, 8); console.log(k); })();
