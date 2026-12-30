function P(a) { this.a = a; } function helper() { return this.a; } P.prototype.m = helper; P.prototype.n = P; console.log(new P(3).m(), new P(1).n === P, Object.keys(new P(2)));
