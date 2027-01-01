class C { abs() { return 1; } } const mk = () => { C.prototype.constructor = C; return C; }; const K = mk(); console.log(new K(3), new K(2).constructor === C);
