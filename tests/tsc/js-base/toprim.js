class A { [Symbol.toPrimitive](h) { return h; } } console.log(`${new A()}`, new A() + "");
