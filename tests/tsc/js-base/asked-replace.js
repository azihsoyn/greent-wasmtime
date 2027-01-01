class A { [Symbol.replace](s, r) { return s + r; } } console.log("ab".replace(new A(), "c"));
