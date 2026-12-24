{ const e = new Error("bad"); e.code = "E1"; console.log(e.code, Object.keys(e), "code" in e, "code" in new Error("x"), JSON.stringify(e)); const f = new TypeError("t"); console.log(f.code, Object.keys(f)); }
{ class HttpError extends Error { constructor(s, m) { super(m); this.name = "HttpError"; this.code = s; } } const e = new HttpError(404, "nf"); const g = new Error("g"); g.code = 7; console.log(e.code, g.code, Object.keys(e)); }
{ try { try { null.x; } catch (e) { e.extra = [1]; throw e; } } catch (e) { console.log(e.extra, e instanceof TypeError); } }
{ const o = { toJSON(k) { return { k }; } }; console.log(JSON.stringify({ z: o }), JSON.stringify([o]), JSON.stringify(o)); class A { toJSON() { return [1]; } } console.log(JSON.stringify({ a: new A() })); }
{ const p = () => { const a = () => { let v = b(); return v; }; const b = () => 1; return a(); }; console.log(p()); }
{ const p = () => { const a = (n) => { let v = b(n); return v; }; const b = (n) => { if (n > 0) return a(n - 1); return 7; }; return a(2); }; console.log(p()); }
{ const p = () => { const a = () => b(); const b = () => c(0); const c = (n) => { if (n) { return a(); } return 7; }; return a(); }; console.log(p()); }
{ const p = () => { let i = 0; const a = () => { let v = b(); while (i++ < 2) { const r = b(); v = v + r; } return v; }; const b = () => { if (i > 5) { const v = a(); return v; } return Number("3"); }; return a(); }; console.log(p()); }
{ const p = (s) => { let i = 0; const a = () => { let v = b(); while (s[i] === "+") { i++; const r = b(); v = v + r; } return v; }; const b = () => { if (s[i] === "(") { i++; const v = a(); i++; return v; } let n = ""; while (/\d/.test(s[i])) n += s[i++]; return Number(n); }; return a(); }; console.log(p("2+(3+4)")); }
{ const p = (s) => { let i = 0; const b = () => { let n = ""; while (/\d/.test(s[i])) n += s[i++]; return Number(n); }; return b(); }; console.log(p("23")); }
{ const s = "23"; let i = 5; console.log(/\d/.test(s[i]), /u/.test(s[i])); }
{ const f = (s, i) => /u/.test(s[i]); console.log(f("ab", 5)); }
{ const s = "23"; let i = 5; const x = s[i]; console.log(x); console.log(/u/.test(x)); }
{ const s = "23"; let i = 5; console.log("undef".includes(s[i]), "a".concat(s[i]), "xundefined".indexOf(s[i]), "ab".startsWith(s[i])); }
{ const s = "23"; let i = 5; console.log(Number(s[i]), parseInt(s[i]), s[i] + "a", s[i] === undefined, isNaN(s[i]), s[i] < "a", [s[i]].join()); }
{ const s = "23"; let i = 5; let n = "a"; n += s[i]; console.log(n, encodeURIComponent(s[i]), `${s[i]}`); }
{ const f = (x) => /l/.test(x); console.log(f(null), f("l"), f(5)); }
{ const s = "23"; let i = 5; const m = new Map([["undefined", 1]]); console.log(m.get(s[i]), { [s[i]]: 1 }, ["a"].includes(s[i])); }
{ const f = (x) => { const [a, b] = x; return [a, b]; }; console.log(f([1, 2]), f("xy"), f(new Map([[1, 2]])), f(new Set([5, 6, 7]))); }
{ const f = (x) => { const [a, b] = x; return [a, b]; }; function* g() { let i = 0; while (true) yield i++; } console.log(f(g())); }
{ const f = (x) => { const [a, ...b] = x; return [a, b]; }; function* g() { yield 1; yield 2; yield 3; } console.log(f(g()), f([1]), f(new Set([5, 6, 7]))); }
{ class R { *[Symbol.iterator]() { try { yield 1; yield 2; yield 3; } finally { console.log("closed"); } } } const [a, b] = new R(); console.log(a, b); const f = (x) => { const [a, b] = x; return a + b; }; console.log(f(new R())); }
{ const f = (x) => { try { const [a] = x; return a; } catch (e) { return e.constructor.name; } }; console.log(f({}), f(5), f(null), f([3])); }
{ class Stack { #xs = []; push(x) { this.#xs.push(x); return this; } get top() { return this.#xs.at(-1); } static of(...a) { const s = new Stack(); a.forEach((x) => s.push(x)); return s; } } console.log(Stack.of(1, 2).top); }
{ const deepEqual = (a, b) => { if (a === b) return true; if (typeof a !== "object" || typeof b !== "object" || !a || !b) return false; const k = Object.keys(a); return k.length === Object.keys(b).length && k.every((x) => deepEqual(a[x], b[x])); }; console.log(deepEqual({ a: [1, { b: 2 }] }, { a: [1, { b: 2 }] }), deepEqual({ a: 1 }, { a: 2 })); }
{ const deepMerge = (a, b) => { const o = { ...a }; for (const [k, v] of Object.entries(b)) o[k] = v && typeof v === "object" && !Array.isArray(v) ? deepMerge(o[k] ?? {}, v) : v; return o; }; console.log(deepMerge({ a: { x: 1 }, b: 2 }, { a: { y: 2 }, c: [1] })); }
{ const curry = (f) => function g(...a) { return a.length >= f.length ? f(...a) : (...b) => g(...a, ...b); }; console.log(curry((a, b, c) => a + b + c)(1)(2)(3)); }
{ const gen = function* () { let i = 0; while (true) { const r = yield i++; if (r) i = r; } }; const g = gen(); console.log(g.next().value, g.next().value, g.next(10).value, g.return(5), g.next()); }
{ const s = "The quick brown fox"; console.log(s.split(" ").map((w) => w[0].toUpperCase() + w.slice(1).toLowerCase()).join(" "), s.match(/\b\w/g).join(""), s.replace(/(\w+) (\w+)/, "$2 $1"), [...s.matchAll(/o/g)].map((m) => m.index)); }
{ const grouped = Object.groupBy([{ t: "a", n: 1 }, { t: "b", n: 2 }, { t: "a", n: 3 }], (x) => x.t); console.log(grouped, Map.groupBy([1, 2, 3], (x) => x % 2)); }
{ const tree = { v: 1, kids: [{ v: 2, kids: [] }, { v: 3, kids: [{ v: 4, kids: [] }] }] }; const sum = (n) => n.v + n.kids.reduce((s, k) => s + sum(k), 0); console.log(sum(tree)); function* walk(n) { yield n.v; for (const k of n.kids) yield* walk(k); } console.log([...walk(tree)]); }
{ let { a, b: { c = 5, ...rest } = {}, ...others } = { a: 1, b: { d: 2, e: 3 }, f: 4 }; [a, c] = [c, a]; console.log(a, c, rest, others); }
{ label: for (let i = 0; i < 3; i++) { for (let j = 0; j < 3; j++) { if (j === 1) continue label; if (i === 2) break label; console.log(i, j); } } switch (typeof 1) { case "string": console.log("s"); default: console.log("d"); case "x": console.log("fall"); } }
{ const d = new Date(Date.UTC(2024, 1, 29, 12, 30)); console.log(d.toISOString(), d.getUTCDay(), JSON.stringify({ d }), new Date("2024-01-01") < d, d - new Date(0)); }
{ class EventEmitter { constructor() { this.h = {}; } on(e, f) { (this.h[e] ||= []).push(f); return () => { this.h[e] = this.h[e].filter((x) => x !== f); }; } emit(e, ...a) { (this.h[e] || []).forEach((f) => f(...a)); } } const em = new EventEmitter(); const off = em.on("x", (a, b) => console.log("x", a, b)); em.emit("x", 1, 2); off(); em.emit("x", 3); em.emit("none"); }
{ console.log([3, 1, 2].toSorted(), [1, 2, 3].with(1, 9), [1, [2, [3]]].flat(Infinity), Array.from("abc", (c) => c + c), Array.of(1, 2), [..."ab"].entries().toArray(), Array.from({ length: 3 }, (_, i) => i * i), new Array(3).fill(0)); }
{ console.log(0.1 + 0.2, (1234.5678).toFixed(2), parseInt("42px"), Number(""), Number("0x1f"), +"1e3", 5 / 0, -5 % 3, 2 ** -1, 7 >>> 1, ~~3.7, (255).toString(2), Number.MAX_SAFE_INTEGER); }
{ console.log(null ?? "d", 0 || "x", "" ?? "e", undefined?.x, [1, 2, 3].at(-1), typeof null, void 0, [] + {}, [] == false, null == undefined, NaN !== NaN, "b" > "a"); }
{ try { try { throw new Error("in", { cause: "c" }); } finally { console.log("fin"); } } catch ({ message, cause }) { console.log(message, cause); } const e = new AggregateError([new Error("1")], "all"); console.log(e.errors.length, e.message, e instanceof Error); }
{ var fns = []; for (var i = 0; i < 3; i++) fns.push(() => i); for (let j = 0; j < 3; j++) fns.push(() => j); console.log(fns.map((f) => f())); console.log(hoisted()); function hoisted() { return "h"; } }
{ const ws = new WeakMap(); const key = {}; ws.set(key, 1); console.log(ws.get(key), ws.has({})); console.log(structuredClone({ a: new Date(0), b: new Set([1]) }), isNaN("x"), [1, 2, 3].includes(NaN), encodeURIComponent("a b&c")); }
{ console.log([5, 25, 100].sort(), ["b", undefined, "a"].sort(), [1, 2, 3, 4].findLast((x) => x % 2), "abc".padStart(5, "*"), "a,b,,c".split(","), "x".repeat(3), " a ".trim() + "|", "abc".at(-1), "aXbX".replaceAll("X", "-")); }
{ function Point(x, y) { this.x = x; this.y = y; } Point.prototype.dist = function () { return Math.hypot(this.x, this.y); }; const pt = new Point(3, 4); console.log(pt.dist(), pt instanceof Point, pt.constructor.name, pt); }
{ const memo = {}; const fib = (n) => memo[n] ?? (memo[n] = n < 2 ? n : fib(n - 1) + fib(n - 2)); console.log(fib(50)); console.log(Object.entries({ b: 1, a: 2 }).sort(([x], [y]) => x.localeCompare(y)).map(([k, v]) => `${k}=${v}`).join("&")); }
{ const q = [[0, 0]]; const seen = new Set(["0,0"]); let steps = 0; while (q.length) { const [x, y] = q.shift(); steps++; for (const [dx, dy] of [[1, 0], [0, 1]]) { const k = [x + dx, y + dy]; if (k[0] < 4 && k[1] < 4 && !seen.has(k.join())) { seen.add(k.join()); q.push(k); } } } console.log(steps); }
{ const f = function g(n) { return n < 2 ? 1 : n * g(n - 1); }; console.log(f(5)); }
{ const f = (a) => function g(...b) { return b.length > 2 ? b.length + a : g(...b, 1); }; console.log(f(1)(1)); }
{ const f = (a) => function g(b) { return b > 2 ? b + a : (() => g(b + 1))(); }; console.log(f(1)(1)); }
{ const f = function g() { return typeof g; }; console.log(f(), f.name); }
{ console.log(Map.groupBy([1, 2, 3], (x) => x % 2)); }
{ const m = Map.groupBy([1, 2, 3], (x) => x % 2); console.log(m.get(1), m.size); }
{ console.log(Object.groupBy([1, 2, 3], (x) => x % 2 ? "odd" : "even")); }
{ console.log(undefined?.x, null?.x, undefined?.x.y, null?.[0], undefined?.()); }
{ try { undefined.x; } catch (e) { console.log(e.message); } }
class T1 { static { console.log("block"); } } console.log("after");
class T2 { static a = 1; static { this.b = T2.a + 1; } static c = T2.b + 1; } console.log(T2.a, T2.b, T2.c);
class T3 { static m = new Map(); static { for (const k of ["a", "b"]) { const v = k + k; T3.m.set(k, v); } } } console.log(T3.m);
{ const f = function g(...b) { return b.length > 2 ? b.length : g(...b, 1); }; console.log(f(1)); }
{ const f = function g(...b) { return b.length > 2 ? b.length : g(1, 2, 3); }; console.log(f(1)); }
{ const f = (a) => { function g(...b) { return b.length > 2 ? b.length + a : g(...b, 1); } return g; }; console.log(f(1)(1)); }
{ const f = (a) => { const g = (...b) => b.length > 2 ? b.length + a : g(...b, 1); return g; }; console.log(f(1)(1)); }
{ function f(a) { function g(...b) { return b.length > 2 ? b.length + a : g(1, 2, 3); } return g(1); } console.log(f(1)); }
{ function g(...b) { return b.length > 2 ? b.length : g(...b, 1); } console.log(g(1)); }
{ const f = (a) => function g(b) { return b > 2 ? b + a : g(b + 1); }; console.log(f(1)(1)); }
{ const o = { ["k" + 1]: 1, f() { return 2; } }; console.log(o.f(), o); }
{ const o = { _x: 1, get x() { return this._x; }, set x(v) { this._x = v * 2; } }; o.x = 5; console.log(o.x, o); }
{ class Node2 { constructor(v, next = null) { this.v = v; this.next = next; } } class List { constructor() { this.head = null; this.n = 0; } add(v) { this.head = new Node2(v, this.head); this.n++; return this; } *[Symbol.iterator]() { let c = this.head; while (c) { yield c.v; c = c.next; } } } console.log([...new List().add(1).add(2)], new List().add(1)); }
{ const compose = (...fs) => (x) => fs.reduceRight((a, f) => f(a), x); console.log(compose((x) => x + 1, (x) => x * 2)(5)); const pipe = (...fs) => fs.reduce((f, g) => (...a) => g(f(...a))); console.log(pipe((a, b) => a + b, (x) => x * 10)(1, 2)); }
{ const parse = (s) => { let i = 0; const expr = () => { let v = term(); while (s[i] === "+" || s[i] === "-") { const op = s[i++]; const r = term(); v = op === "+" ? v + r : v - r; } return v; }; const term = () => { let v = atom(); while (s[i] === "*" || s[i] === "/") { const op = s[i++]; const r = atom(); v = op === "*" ? v * r : v / r; } return v; }; const atom = () => { if (s[i] === "(") { i++; const v = expr(); i++; return v; } let n = ""; while (/\d/.test(s[i])) n += s[i++]; return Number(n); }; return expr(); }; console.log(parse("2*(3+4)-10/5")); }
{ const store = (r, s) => { const ls = new Set(); return { get: () => s, dispatch(a) { s = r(s, a); ls.forEach((l) => l(s)); return a; }, sub(l) { ls.add(l); return () => ls.delete(l); } }; }; const st = store((s = { n: 0 }, a) => a.type === "inc" ? { ...s, n: s.n + (a.by ?? 1) } : s, undefined); st.sub((s) => console.log("s", s)); st.dispatch({ type: "@@init" }); st.dispatch({ type: "inc" }); st.dispatch({ type: "inc", by: 5 }); console.log(st.get()); }
{ const t = (s, ...v) => s.raw.map((x, i) => x + (v[i] ?? "")).join("|"); console.log(t`a${1}b${2}c`, String.raw`\n${1}`); }
{ const csv = "a,b\n1,2\n3,4"; const [h, ...rows] = csv.split("\n").map((l) => l.split(",")); console.log(rows.map((r) => Object.fromEntries(r.map((v, i) => [h[i], +v])))); }
{ const a = [5, 3, 8, 1]; const qs = (x) => x.length < 2 ? x : [...qs(x.slice(1).filter((y) => y < x[0])), x[0], ...qs(x.slice(1).filter((y) => y >= x[0]))]; console.log(qs(a)); a.sort((x, y) => y - x); console.log(a, a.splice(1, 2, "x"), a, a.indexOf("x"), a.reverse()); }
{ let x = 5; x **= 2; x ||= 1; x &&= x + 1; x ??= 3; console.log(x, x > 5 ? "big" : "small", (1, 2), !!"" , +true, -"3", typeof typeof 1); do { x--; } while (x > 20); console.log(x); }
{ const e = new Error("bad"); e.code = "E1"; console.log(e.code, e.message, `${e}`, Object.keys(e)); class HttpError extends Error { constructor(s, m) { super(m); this.name = this.constructor.name; this.status = s; } } try { throw new HttpError(404, "nf"); } catch (x) { console.log(x.name, x.status, x instanceof HttpError, String(x)); } }
{ const it = { from: 1, to: 3, [Symbol.iterator]() { let c = this.from, t = this.to; return { next: () => c <= t ? { value: c++, done: false } : { value: undefined, done: true } }; } }; console.log([...it], Math.max(...it)); const [p, , q] = it; console.log(p, q); }
{ const m = [[1, 2], [3, 4]]; console.log(m[0].map((_, i) => m.map((r) => r[i])), m.flat().reduce((a, b) => a + b), Array.isArray(m), m.toString(), m.join(";")); }
{ function outer() { let c = 0; return { inc: () => ++c, dec: () => --c, get value() { return c; } }; } const k = outer(); k.inc(); k.inc(); k.dec(); console.log(k.value); }
{ const s = new Set([1, 2, 3]), u = new Set([2, 3, 4]); console.log(s.union(u), s.intersection(u), s.difference(u), s.symmetricDifference(u), s.isSubsetOf(u)); console.log([..."héllo"].length, "a-b_c".split(/[-_]/), "abc".codePointAt(1), String.fromCharCode(72, 105)); }
{ console.log(JSON.stringify({ a: [1, null, undefined, () => 1], b: undefined, c: new Date(0), d: { toJSON() { return "j"; } } }, null, 2), JSON.parse('{"a":[1,{"b":null}]}', (k, v) => typeof v === "number" ? v + 1 : v), JSON.stringify("a\"b\n")); }
{ const fz = Object.freeze({ a: 1 }); console.log(Object.isFrozen(fz)); const { length } = "abc"; console.log(length); console.log(Object.getOwnPropertyNames({ a: 1, b: 2 }), "a" in fz, delete { a: 1 }.a); }
(function (root) { console.log(typeof root); })(this);
