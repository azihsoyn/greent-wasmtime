const log = [];
async function a1(x) { if (x > 2) return "big"; if (x < 0) throw new Error("neg"); log.push("a1 " + x); }
async function a2() { return a1(5); }
async function a3() { return; }
async function a4(x) { for (const i of [1, 2, 3]) { if (i === x) return i * 2; } return -1; }
async function a5() { try { return 1; } finally { log.push("fin"); } }
async function a6() { switch (3) { case 3: return "s"; default: return "d"; } }
const a7 = async (x) => x + 1; const a8 = async () => { }; const a9 = async () => { throw 5; };
class K { constructor() { this.v = 3; } async m(d) { return this.v + d; } async n() { return this.m(1); } static async s() { return K.name; } }
async function thenable() { return { then(ok) { ok("from then"); } }; }
async function nested() { const f = (x) => { return x * 2; }; return [1, 2].map(f); }
async function defaults(a = 1, { b = 2 } = {}, ...r) { return a + b + r.length; }
async function shadow(e) { const p = 3; return e + p; }
async function labels() { outer: for (let i = 0; i < 3; i++) for (let j = 0; j < 3; j++) { if (j === 1) continue outer; if (i === 2) return "l" + i + j; } }
async function order() { log.push("body"); return "o"; }
async function main() {
  console.log(await a1(3), await a1(1), await a2(), await a3(), await a4(2), await a4(9), await a5(), await a6(), await a7(1), await a8());
  for (const f of [() => a1(-1), a9, () => a7()]) try { console.log(await f()); } catch (e) { console.log("caught", e instanceof Error ? e.message : e); }
  const k = new K(); console.log(await k.m(4), await k.n(), await K.s(), await thenable(), await nested(), await defaults(), await defaults(5, { b: 1 }, 7, 8), await shadow(4), await labels());
  const p = order(); log.push("after"); p.then((x) => log.push("then " + x)); Promise.resolve().then(() => log.push("job")); await null; await null; await null;
  const ps = [a2(), a3(), order()]; for (let i = 0; i < 3; i++) ps[i].then((x) => log.push(i + " " + x)); await a2().then((x) => log.push("last " + x));
  console.log(log.join(", "), a3() instanceof Promise, typeof a8().then);
  const fs = []; for (let i = 0; i < 3; i++) { const k = i * 2; fs.push(() => [i, k]); } console.log(fs.map((f) => f()).join(" "));
  let q = 1; const g = () => q; q = 2; const w = (x) => () => { x++; return x; }; const h = w(5); h(); console.log(g(), h());
  function pm(x, y) { var x = 3; return () => x + y; } function pn(x) { [x] = [9]; return () => x; } function po(x) { for (x of [1, 2]); return () => x; } function pq(x) { function x() { return 7; } return () => typeof x; } console.log(pm(1, 2)(), pn(1)(), po(0)(), pq(1)());
  const deep = (a) => (b) => { const c = a + b; return (d) => { const e = c + d; return () => [a, b, c, d, e]; }; }; console.log(deep(1)(2)(3)()); const str = "s", nul = null, und = undefined, bool = true, obj = { z: 1 }; console.log((() => str)(), (() => nul)(), (() => und)(), (() => bool)(), (() => obj)().z, (() => [str, bool])());
}
main().then(() => console.log("end"), (e) => console.log("bad", e));
