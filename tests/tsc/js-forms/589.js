function P() { this.a = 1; } P.prototype.m = function () {}; P.prototype.k = 2; const o = new P(); const ks = []; for (const k in o) ks.push(k); console.log(ks, Object.keys(o), "m" in o);
