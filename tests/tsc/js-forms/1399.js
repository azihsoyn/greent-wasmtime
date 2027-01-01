function mk(k) { class N {} N.prototype.code = k; return new N(); } console.log(mk("A").code, mk(() => 3).code());
