class A { constructor() { this.k = 1; } m() { return "m" + this.k; } get g() { return 2; } static s() {} } const a = new A(); console.log(Object.getOwnPropertyNames(Object.getPrototypeOf(a)));
