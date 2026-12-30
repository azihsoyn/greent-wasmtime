function A(x) { this.a = x; if (x > 5) return; this.big = false; this.s = "q"; this.n = 1; } var a = new A(9); console.log(a, a.big, a.s, a.n, "big" in a, Object.keys(a));
