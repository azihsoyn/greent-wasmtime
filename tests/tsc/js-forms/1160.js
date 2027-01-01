class Q { constructor() { this.a = 1; } get z() { return this.a; } get w() { return 7; } } function h(c, k) { return c.prototype[k]; } console.log(h(Q, "w"), new Q().z);
