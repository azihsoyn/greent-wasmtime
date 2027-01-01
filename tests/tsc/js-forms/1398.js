function mk(code) { function N() {} N.prototype.code = code; return new N(); } console.log(mk("A").code, mk("B").code);
