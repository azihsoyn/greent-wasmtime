class A { "x y"() { return 1; } get "a b"() { return 2; } "é1"() { return 3; } } const a = new A(); console.log(a["x y"](), a["a b"], a["é1"]());
