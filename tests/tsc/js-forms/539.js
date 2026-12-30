class A { constructor(x) { this.a = x; for (const i of [1, 2]) { if (x > 5) return; } this.big = false; } } var a = new A(9); console.log(a, a.big);
