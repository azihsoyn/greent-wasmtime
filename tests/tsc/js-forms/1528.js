function mk(k) { const Q = function Inner() { this.k = k; }; Q.prototype.z = function () { return k; }; return Q; } const M = mk(3); console.log(new M(), M.name, String(new M().constructor.name));
