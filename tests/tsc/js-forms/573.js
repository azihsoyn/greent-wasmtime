function P() { this.a = 1; } P.prototype.m = function () {}; P.prototype.k = 2; var ks = []; for (var k in new P()) ks.push(k); console.log(ks);
