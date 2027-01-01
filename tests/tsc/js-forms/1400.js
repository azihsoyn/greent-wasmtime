function mk(k) { class N {} N.prototype.code = k.toUpperCase(); return new N(); } console.log(mk("a").code);
