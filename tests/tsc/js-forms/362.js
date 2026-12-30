const f = (C) => Object.getOwnPropertyNames(C.prototype); class A { m() {} get g() { return 1; } } console.log(f(A));
