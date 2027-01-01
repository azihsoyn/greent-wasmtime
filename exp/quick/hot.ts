// A fixed amount of work in functions that call small ones: an evaluator and vectors.
class V { x: number; y: number; constructor(x: number, y: number) { this.x = x; this.y = y; } add(o: V): V { return new V(this.x + o.x, this.y + o.y); } dot(o: V): number { return this.x * o.x + this.y * o.y; } scale(k: number): V { return new V(this.x * k, this.y * k); } }
interface E { ev(a: number[]): number; }
class N implements E { v: number; constructor(v: number) { this.v = v; } ev(a: number[]): number { return this.v; } }
class A implements E { i: number; constructor(i: number) { this.i = i; } ev(a: number[]): number { return a[this.i]; } }
class B implements E { o: string; l: E; r: E; constructor(o: string, l: E, r: E) { this.o = o; this.l = l; this.r = r; } ev(a: number[]): number { const x = this.l.ev(a), y = this.r.ev(a); return this.o === "+" ? x + y : this.o === "-" ? x - y : x * y; } }
const e: E = new B("+", new B("*", new A(0), new N(3)), new B("-", new A(1), new B("*", new A(2), new N(0.5))));
function step(i: number): number { const v = new V(i, 1).add(new V(2, i)).scale(0.5); return v.dot(new V(1, 1)) + e.ev([i, i + 1, i + 2]); }
let s = 0;
const n = 2500000 * 8;
for (let i = 0; i < n; i++) s += step(i);
console.log(s); export {};
