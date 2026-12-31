class A { static k = 1; q: any = 1; constructor() {} }
class B extends A { v: any; constructor(o?: { k?: number }, p?: number) { super(); this.v = o === undefined ? "none" : o.k; if (p) this.v += p; } }
class C extends B { constructor(a: number, b: number, c: number) { super({ k: a }, b + c); } }
function g(x: any): any { return x.k; }
function mk(x: any): any { return new x({ k: 3 }, 4); }
function m3(x: any): any { return new x(1, 2, 3); }
console.log(g(A), g(B), g(C), mk(A).q, mk(B).v, m3(C).v, typeof (B as any));
const all: any[] = [A, B, C]; console.log(all.map((c) => typeof c), new all[2](1, 1, 1).v);
