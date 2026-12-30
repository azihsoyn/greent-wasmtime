class A { get g() { return 1; } static s() {} } const f = (o) => ["g" in o, "s" in o, "toString" in o, "constructor" in o]; console.log(f(new A()), f({}), f([]));
