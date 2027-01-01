const F = Symbol("espree's own"); class A { [F]() { return 1; } } const Q = Symbol('a"b c\\d(;x)'); class B extends A { [Q]() { return this[F]() + 1; } } console.log(new B()[Q]());
