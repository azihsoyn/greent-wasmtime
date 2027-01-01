function mk(code) { class N {} N.prototype.code = code; return N; } const A = mk("A"), B = mk("B"); console.log(new A().code, new B().code);
