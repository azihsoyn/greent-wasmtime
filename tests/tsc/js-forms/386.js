function F(a) { this.a = a; } F.prototype = { "a": 1, dbl: function () { return this.a * 2; } }; const f = Object.create(F.prototype); f["a"] = 3; console.log(f.dbl());
