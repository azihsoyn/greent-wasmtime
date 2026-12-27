function P(x) { if (x > 5) return { big: x }; this.x = x; } P.prototype.g = function () { return this.x; };
console.log(new P(1).g(), new P(9).big, new P(9) instanceof P);
