const t = (n, m) => { let p = Promise.resolve(); for (let i = 1; i <= n; i++) p = p.then(() => console.log(m + i)); return p; };
class A extends Promise {} class B extends Promise { then(a, b) { return super.then(a, b); } }
const mk = (C) => { let go; const d = new C((r) => { go = r; }); return [d, go]; };
(async () => {
  for (const C of [Promise, A, B]) {
    console.log("--", C.name);
    let [d, go] = mk(C); go(1); let w = t(6, "x"); console.log("await", await d); await w;
    w = t(8, "y"); (async () => d)().then(() => console.log("returned")); await w;
    w = t(8, "z"); d.then((v) => v).finally(() => console.log("fin")).then(() => console.log("after")); await w;
    w = t(8, "r"); Promise.resolve().then(() => d).then(() => console.log("inner")); await w;
    w = t(8, "s"); C.resolve(1).then(() => console.log("static")); await w;
    w = t(8, "u"); const e = C.resolve(4); console.log("st", await e); await w;
    w = t(8, "l"); Promise.all([d, e]).then(() => console.log("all")); await w;
    w = t(8, "c"); mk(C); const [f, g] = mk(C); f.catch(() => 1).then(() => console.log("caught")); g(2); await w;
  }
})();
