import C from "./c.js"; const mk = () => { C.prototype.abs = C.prototype.toString; return C; }; console.log(new C(5).abs()); const K = mk(); console.log(new K(2).abs());
