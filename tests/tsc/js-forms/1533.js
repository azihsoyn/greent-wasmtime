exports.q = function Zed() { this.b = 1; }; console.log(new exports.q()); exports.q.prototype.k = function () { return 7; }; console.log(new exports.q().k());
