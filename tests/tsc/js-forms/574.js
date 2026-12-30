function P() { this.a = 1; } P.prototype = { constructor: P, m: function () {} }; var ks = []; for (var k in new P()) ks.push(k); console.log(ks, "m" in new P(), Object.keys(new P()));
