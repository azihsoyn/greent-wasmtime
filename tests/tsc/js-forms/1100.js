var S = function (x) { this.t = x; }; S.prototype.text = function () { return this.t; }; console.log(S.prototype === S.prototype, new S(1).text());
