function mk(k) { class N {} N.prototype.code = k; return new N(); } const n = mk("A"); n.code = "Z"; console.log(n.code, mk("B").code);
