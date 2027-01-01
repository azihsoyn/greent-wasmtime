// The whole program is one loop at the top level that calls small functions: it is never entered again.
class V { x: number; y: number; constructor(x: number, y: number) { this.x = x; this.y = y; } add(o: V): V { return new V(this.x + o.x, this.y + o.y); } dot(o: V): number { return this.x * o.x + this.y * o.y; } scale(k: number): V { return new V(this.x * k, this.y * k); } }
function mix(a: number, b: number): number { return (a * 31 + b) % 1000003; }
let s = 0;
for (let i = 0; i < 20000000; i++) { const v = new V(i, 1).add(new V(2, i)).scale(0.5); s = mix(s, v.dot(new V(1, 1))); }
console.log(s); export {};
