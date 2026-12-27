const tag = Symbol("tag"); class A { [tag] = 1; b = 2; } console.log(new A(), new A()[tag]);
