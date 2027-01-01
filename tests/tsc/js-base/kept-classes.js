class P { constructor(x, y) { this.x = x; this.y = y; } add(o) { return new P(this.x + o.x, this.y + o.y); } len() { return Math.hypot(this.x, this.y); } }
class Q extends P { static made = 0; #k = 3; constructor(x) { super(x, 1); Q.made++; } len() { return super.len() + this.#k; } get z() { return this.#k; } }
class R { constructor() { this.a = 1; } }
console.log(new P(1, 2).add(new Q(3)), new Q(3).len(), Q.made, new Q(1) instanceof P, new Q(2).z, new R().constructor === R);
