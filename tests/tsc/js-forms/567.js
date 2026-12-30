class A { v = 1; m() { return this.v; } } console.log(new A().m === A.prototype.m, A.prototype.m === A.prototype.m);
