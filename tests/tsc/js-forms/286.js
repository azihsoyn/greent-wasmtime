class A { m() { return 1; } } const a = new A(); console.log("m" in a, "z" in a, "constructor" in a, "toString" in a);
