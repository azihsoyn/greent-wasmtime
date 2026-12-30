class A { constructor(x) { try { if (x > 5) throw 1; this.big = false; } catch { this.k = 1; } } } var a = new A(9); console.log(a, a.big);
