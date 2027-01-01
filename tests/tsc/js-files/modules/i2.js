import C from "./c.js"; const mk = () => { C.prototype.constructor = C; return C; }; const K = mk(); console.log(new K(2).constructor === C, new K(3));
