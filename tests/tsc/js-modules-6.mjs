// Small programs with async functions: iterators, streams and timers,
// and methods as listeners.
{
  const q = (v) => { const p = Object.getPrototypeOf(v); return p === null ? "null" : p === Object.prototype ? "O" : Object.getPrototypeOf(p) === null ? "nn" : "deep"; }; console.log(q(new Date()), q(new Error("x")), q(/a/), q(Buffer.from("a")), q(new Uint8Array(1)), q(new Set()), q(Promise.resolve(1)), q(() => 1), q("a"), q(1));
}
await new Promise((done) => setTimeout(done, 5));
{
  function f(a, b) { return a + b; } const g = async (x) => x, o = { m(q) { return q; }, get k() { return 1; } }; console.log(String(f), g.toString(), o.m.toString(), String(function* () {}), String(Math.max), String(class {}));
}
await new Promise((done) => setTimeout(done, 5));
{
  const f = (v) => typeof v?.[Symbol.asyncIterator]; console.log(["a", [], {}, (async function* () {})(), 1].map(f).join()); console.log(typeof [][Symbol.iterator], typeof ""[Symbol.iterator], Symbol.iterator in [], Symbol.iterator in new Map());
}
await new Promise((done) => setTimeout(done, 5));
