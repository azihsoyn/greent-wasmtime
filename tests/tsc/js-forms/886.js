class A { #x = 1; m() { return "A" + this.#x; } } class B extends A { m() { return "B" + super.m(); } } const f = A.prototype.m; const b = new B(); console.log(f.call(b), b.m(), f.call(new A()));
