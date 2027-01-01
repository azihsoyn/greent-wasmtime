var S = function S(x) { this.t = x; }; var p = S.prototype; p.text = function () { return this.t; }; console.log(p === S.prototype, new S(1).text());
