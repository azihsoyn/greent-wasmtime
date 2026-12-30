function P(a) { this.a = a; } P.prototype.k = 5; const x = new P(1); console.log(x.k, x["k"], "k" in x, Object.keys(x));
