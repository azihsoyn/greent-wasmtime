class P { constructor(a) { this.a = a; } fill(x) { this.b = x; } } P.prototype.b = false; const p = new P(1); console.log(p.b, p); p.fill(true); console.log(p.b, p);
