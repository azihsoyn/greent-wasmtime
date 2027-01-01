class A { *[Symbol.iterator]() { yield 1; yield 2; } } console.log([...new A()], Math.max(...new A())); const [q] = new A(); console.log(q);
