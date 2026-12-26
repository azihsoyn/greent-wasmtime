{ console.log([1, 2, 3].reduceRight((a, b) => a + "-" + b), [[1], [2], [3]].reduceRight((a, b) => a.concat(b)), [1, 2, 3].reduceRight((a, b) => a - b), ["a"].reduceRight((a, b) => a + b)); try { [].reduceRight((a, b) => a); } catch (e) { console.log(e.message); } }
{ function* g_2() { const x = yield* h_2(); console.log("r", x); } function* h_2() { const y = yield 1; const z = yield y + 1; return y * z; } const it = g_2(); console.log(it.next(), it.next(4), it.next(10)); }
{ function* i1_3() { try { yield "a"; } catch (e) { console.log("in", e.message); yield "c"; } finally { console.log("fin"); } return 9; } function* o1_3() { try { const r = yield* i1_3(); console.log("r", r); yield "z"; } catch (e) { console.log("out", e.message); } } const a = o1_3(); console.log(a.next(), a.throw(new Error("x")), a.next(), a.next()); const b = o1_3(); b.next(); console.log(b.return(3)); const c = o1_3(); c.next(); c.throw(new Error("1")); console.log(c.throw(new Error("2"))); }
{ function* p_4() { yield* [1, 2]; const q = yield* "ab"; console.log(q); yield* new Set([5]); } console.log([...p_4()]); function* deep_4(n) { if (n === 0) { return yield "leaf"; } return (yield* deep_4(n - 1)) + n; } const d = deep_4(3); d.next(); console.log(d.next("v")); }
{ const t1 = { then(r) { r(5); } }; (async () => { console.log(await t1); console.log(await Promise.all([t1, 2]), await Promise.resolve(t1)); })(); }
{ class Query_6 { constructor(q) { this.q = q; } where(x) { this.q += " " + x; return this; } then(ok, bad) { return Promise.resolve(this.q + "!").then(ok, bad); } } (async () => { const rows = await new Query_6("select").where("a"); console.log(rows.length, rows); const f = async () => new Query_6("z"); console.log(await f()); new Query_6("k").then((v) => console.log(v)); })(); }
{ const bad = { then(ok, no) { no(new Error("nope")); ok(1); } }; const thr = { then() { throw new TypeError("t"); } }; (async () => { for (const x of [bad, thr]) try { await x; } catch (e) { console.log(e.name, e.message); } console.log(await { then: 5 }); })(); Promise.resolve(1).then(() => ({ then(r) { r("chained"); } })).then((v) => console.log(v)); }
{ class Q_8 { constructor(q) { this.q = q; } then(ok, bad) { return Promise.resolve(this.q + "!").then(ok, bad); } } (async () => { const rows = await new Q_8("select"); console.log(rows.length, rows); })(); }
{ class Q_9 { constructor(q) { this.q = q; } then(ok, bad) { return Promise.resolve(this.q + "!").then(ok, bad); } } new Q_9("k").then((v) => console.log(v)); }
{ class Q_10 { constructor(q) { this.q = q; } then(ok, bad) { return Promise.resolve(this.q + "!").then(ok, bad); } } const f = async () => new Q_10("z"); (async () => { console.log(await f()); })(); }
{ class Q_11 { constructor(q) { this.q = q; } then(ok) { ok(this.q); } } async function f_11() { return new Q_11("z"); } (async () => { console.log(await f_11()); })(); }
{ function h_12(ok) { return Promise.resolve("a").then(ok); } h_12((v) => console.log(v)); }
{ function h_13(ok, bad) { return Promise.resolve("a").then(ok, bad); } h_13((v) => console.log(v)); }
{ class Q_14 { then(ok) { return Promise.resolve("a").then(ok); } } new Q_14().then((v) => console.log(v)); }
{ class Q_15 { go(ok) { return Promise.resolve("a").then(ok); } } new Q_15().go((v) => console.log(v)); }
{ class Q_16 { constructor(q) { this.q = q; } go(ok) { return Promise.resolve(this.q + "!").then(ok); } } new Q_16("k").go((v) => { console.log(v); }); }
{ function h_17(cb) { return [1, 2].map(cb); } console.log(h_17((x) => "n" + x), h_17((x) => x * 2)); function w_17(ok) { return new Promise((r) => r(3)).then(ok).catch(ok); } w_17((v) => ({ v })).then((x) => console.log(x)); w_17(undefined).then((x) => console.log(x)); }
{ const ok = (v) => console.log(v); Promise.resolve("a").then(ok); }
{ function h_19(ok) { return Promise.resolve("a").then(ok); } h_19((v) => 5); }
{ function h_20(ok) { return Promise.resolve("a").then(ok); } h_20((v) => "s"); console.log(1); }
{ function h_21(ok) { return Promise.resolve("a").then((x) => ok(x)); } h_21((v) => console.log(v)); }
{ function h_22(ok) { Promise.resolve("a").then(ok); } h_22((v) => console.log(v)); }
{ function h_23(ok) { Promise.resolve(1).then(ok); } h_23((v) => { console.log(v); }); }
{ const t1 = { then(r) { r(5); } }; (async () => { console.log(typeof t1.then); const y = await t1; console.log(y); })(); }
{ const t1 = { then(r) { r(5); } }; const f = async () => { const y = await t1; console.log(y); }; f(); }
function m_tn() { const t1 = { then(r) { r(5); } }; const f = async () => { const y = await t1; console.log(y); }; f(); } m_tn();
{ const t1 = { then(r) { r(5); } }; Promise.resolve(t1).then((v) => console.log(v)); }
{ const t1 = { then: (r) => r(5) }; Promise.resolve(t1).then((v) => console.log(v)); }
{ const t1 = { a: 1, then(r) { r(this.a); } }; Promise.resolve(t1).then((v) => console.log(v)); }
