// Small programs with async functions: promises with properties of their own,
// and methods that override each other.
{
  class R { r(fn) { if (typeof fn !== "function") throw new TypeError("no"); let x; try { x = fn(); } catch (e) { return Promise.reject(new Error("sync " + e.message, { cause: e })); } if (!x || typeof x.then !== "function") return Promise.reject(new Error("Result is not a promise.")); return x; } } try { await new R().r(5); } catch (e) { console.log(e.message); }
}
await new Promise((done) => setTimeout(done, 5));
{
  class A { async m() {} go(x) { return this.m(x); } } class B extends A { async m(x) { return x; } } new B().go(3).then(console.log); class C { *g() {} l(x) { return [...this.g(x)]; } } class D extends C { *g(n) { for (let i = 0; i < n; i++) yield i; } } console.log(new D().l(3), new C().l(3));
}
await new Promise((done) => setTimeout(done, 5));
{
  let off; const p = new Promise((r) => { off = () => r("off"); }); if (p.off === undefined) p.off = off; console.log(typeof p.off); p.off(); console.log(await p);
}
await new Promise((done) => setTimeout(done, 5));
{
  const p = Promise.resolve(1); p.cancel = () => "c"; const g = (x) => x.cancel(); console.log(g(p), await p); const q = Object.assign(Promise.resolve(2), { tag: "t" }); console.log(q.tag, await q);
}
await new Promise((done) => setTimeout(done, 5));
{
  const f = () => new Promise((r) => r(1)); const p = f(); console.log(p.off === undefined, p.nothing);
}
await new Promise((done) => setTimeout(done, 5));
{
  const { promise, resolve } = Promise.withResolvers(); promise.off = () => "o"; console.log(promise.off()); resolve(1); const { promise: q } = Promise.withResolvers(); q.tag = 2; console.log(q.tag, await promise);
}
await new Promise((done) => setTimeout(done, 5));
