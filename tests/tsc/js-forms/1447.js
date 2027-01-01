var J = (E) => { var Ct = class { }; var Pt = class extends Ct { constructor() { super(); this.a = 1; } }; E.P = Pt; }; const w = {}; J(w); console.log(new w.P(), w.P, w.P.name);
