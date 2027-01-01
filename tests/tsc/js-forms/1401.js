function mk(o) { class N {} N.prototype.code = o.x; return new N(); } console.log(mk({ x: 3 }).code);
