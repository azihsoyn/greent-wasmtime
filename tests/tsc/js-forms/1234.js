var K = Symbol("k"), J = Symbol("j"); class A { [K](t) { return t + 1; } } class B extends A { [J]() { return this[K](1); } } console.log(new B()[J](), new A()[K](5));
