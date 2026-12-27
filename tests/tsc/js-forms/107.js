function sqrt(x) { return new this(x).sq(); } function D(v) { this.constructor = D; this.v = v; } D.prototype.sq = function () { return this.v * this.v; }; D.sqrt = sqrt; console.log(D.sqrt(3));
