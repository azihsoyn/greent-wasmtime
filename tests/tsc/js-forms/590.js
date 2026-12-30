function P() { this.a = 1; } P.prototype = { constructor: P, m() {}, z: 1 }; const ks = []; for (const k in new P()) ks.push(k); console.log(ks);
