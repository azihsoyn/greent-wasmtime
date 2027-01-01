class A { get x() { return 1; } set x(v) { console.log("set", v); } } const a = new A(); a.x = 3; console.log(a.x, "x" in a, Object.keys(a));
