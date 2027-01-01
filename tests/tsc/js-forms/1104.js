function S(x) { this.t = x; } S.prototype.text = function () { return this.t; }; var f = S.prototype.hasOwnProperty; console.log(f.call(new S(1), "t"));
