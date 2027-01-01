function S(x) { this.t = x; } var p = S.prototype; p.text = function () { return this.t; }; p.sel = p.toString; console.log(new S("a").sel());
