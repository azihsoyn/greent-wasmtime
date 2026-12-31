import { T } from "./c.cjs"; import * as a from "./a.mjs"; import { X } from "./p.mjs";
class A extends T("a") { hi() { return this.t + this.m + this.n; } } class B extends T("b", 4) { constructor() { super("sup"); } }
class C extends a.Tag("c") { } class D extends T("a") { }
console.log(A.make(1).hi(), new B().m, new B().n, new C("z").t, new C("z").message, D.make(2).t, D.make(1) instanceof A, new X("w").t, new X("e") instanceof a.U, A.name, String(new C("p")));
