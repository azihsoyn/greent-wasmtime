class V { visit(n) { return this["visit" + n.t](n); } visitA(n) { return "A" + n.v; } visitB(n) { return "B" + this.visit(n.k); } } console.log(new V().visit({ t: "B", k: { t: "A", v: 1 } }));
class P { constructor() { this.q = 1; } m(x) { return this.q + x; } } const a = new P(); for (const k of ["m"]) console.log(a[k](4), typeof a[k], typeof a["zz"]);
class A { a() { return 1; } } class B extends A { b() { return 2; } } const y = new B(); for (const k of ["a", "b"]) if (typeof y[k] === "function") console.log(k, y[k]());
class S { constructor() { this.state = "idle"; } run(e) { const h = this["on_" + e]; if (h) h.call(this, 5); return this.state; } on_go(n) { this.state = "gone" + n; } } const s = new S(); console.log(s.run("x"), s.run("go"));
