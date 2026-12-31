class M{constructor(a){this.a=a}} const w=(...a)=>{return new M(...a)}; w.prototype=M.prototype; const g=x=>x; console.log(w(1) instanceof w, new M(2) instanceof g(w), g(w).prototype===M.prototype);
