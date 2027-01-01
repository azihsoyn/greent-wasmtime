const u = { inh(c, p) { c.super_ = p; } }; function A(x) { this.x = x; } function B(x) { A.call(this, x); } u.inh(B, A); console.log(new B(1).x, B.super_ === A);
