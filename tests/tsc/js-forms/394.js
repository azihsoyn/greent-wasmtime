class F { constructor(a) { this.a = a; } } const f = Object.create(F.prototype); console.log("a" in f, Object.keys(f), f.a); console.log(f); f.a = 3; console.log(f, JSON.stringify(f));
