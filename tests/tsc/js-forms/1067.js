function A(x) { this.x = x; } function B(x) { A.call(this, x); } function inh(c, p) { c.super_ = p; } inh(B, A); console.log(B.super_ === A, new B(1).x);
