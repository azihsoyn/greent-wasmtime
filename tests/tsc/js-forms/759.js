class M{constructor(a){this.a=a}} function mk(c){const w=(...a)=>{return new c(...a)}; w.prototype=c.prototype; return w} const C=mk(M); console.log(C(1) instanceof C, C.prototype===M.prototype);
