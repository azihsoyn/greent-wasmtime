// Values of functions that can be any, where only int32s were seen before.
const b = [2000000000, 2000000000];
function sum(f) { let r = 0; r += f(); return r; }
console.log(sum(() => { let s = 0; b.forEach((x) => { s += x; }); return s; }));
function t(f) { return add(f(), 1); }
function add(a, b) { return a + b; }
console.log(t(() => 1.5), t(() => 4e9));
class A { constructor(f) { this.n = f(); } set(f) { this.n = f(); return this; } }
console.log(new A(() => 1.5), new A(() => 1).set(() => 3e10));
function r(f) { return f(); }
const o = { n: 1 };
o.n = r(() => 0.5);
console.log(r(() => 2.5), o);
let g = 1;
const h = [() => 7.25];
g = h[0]();
console.log(g);
