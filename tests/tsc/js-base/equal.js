class A { constructor() { this.a = 1; } equals(o) { return o.a === this.a; } } console.log(require("util").isDeepStrictEqual(new A(), new A()), new A().equals(new A()));
