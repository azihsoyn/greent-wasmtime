function F(a) { this.a = a; } F.prototype.a = 1; const f = Object.create(F.prototype); console.log("a" in f, Object.keys(f), f.a, f.hasOwnProperty("a")); f.a = 5; console.log(f.a, Object.keys(f), f);
