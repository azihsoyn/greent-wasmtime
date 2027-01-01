function DEF(ctor, name) { ctor.prototype.TYPE = name; ctor.TYPE = name; return ctor; } const S = DEF(function () { this.a = 1; }, "S"); console.log(new S().TYPE, S.TYPE, new S().a);
