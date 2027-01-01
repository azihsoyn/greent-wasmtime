var J = (E, k) => { var Ct = class { }; var Pt = class extends Ct { constructor() { super(); this.a = k; } }; E.P = Pt; }; const w = {}; J(w, 2); console.log(new w.P(), w.P, w.P.name);
