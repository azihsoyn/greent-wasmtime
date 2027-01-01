class A { toString(o) { return "A" + (o ? o.x : ""); } }
class B { get isB() { return true; } toJSON() { return this.toString(); } toString(o) { let s = ""; for (const k of Object.keys(this)) s += k; return s; } }
const a = new A(), b = new B(); b.q = 1;
console.log(String(a), `${a}`, "" + a, a.toString({ x: 1 }));
console.log(String(b), `${b}`, "" + b, JSON.stringify(b), [a, b].join());
