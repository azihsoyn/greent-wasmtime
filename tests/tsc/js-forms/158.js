function P(a) { this.a = a; } P.prototype.k = 5; function r(x) { return x && x["k"]; } console.log(r(new P(1)), r({ k: 2 }), r({}));
