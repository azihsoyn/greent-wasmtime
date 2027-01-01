function mk(k) { class N { set(v) { this.code = v; return this; } } N.prototype.code = k; return new N(); } console.log(mk("A").code, mk("B").set("C").code);
