var S = function S(x) { this.t = x; }; S.prototype.text = function () { return this.t; }; console.log(typeof S.prototype.toString, new S(1).text());
