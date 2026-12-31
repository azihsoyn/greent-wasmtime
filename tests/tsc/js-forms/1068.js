class A { static make() { return new this(); } } class B extends A {} function inh(c, p) { c.super_ = p; } inh(B, A); console.log(B.super_ === A, B.make() instanceof B);
