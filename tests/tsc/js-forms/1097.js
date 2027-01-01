var S = function S(x) { this.t = x; }; S.prototype.text = function () { return this.t; }; S.prototype.sel = S.prototype.toString; console.log(new S("a").sel());
