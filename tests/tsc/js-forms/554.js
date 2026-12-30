class A { constructor() { this.n = 3; this.h = this.h.bind(this); } h() { return this.n; } } var a = new A(), f = a.h; console.log(a.h === f);
