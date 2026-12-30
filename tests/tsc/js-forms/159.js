function P(a) { this.a = a; } P.prototype.k = 5; const x = new P(1); x.k = 6; const y = new P(2); console.log(x.k, y.k, x["k"], y["k"], Object.keys(x), Object.keys(y));
