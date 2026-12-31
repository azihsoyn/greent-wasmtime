function S(x) { this.t = x; } S.prototype.text = function () { return this.t; }; var f = S.prototype.toString; console.log(typeof f, f.call(new S(1)));
