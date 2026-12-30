class A { m() {} } const a = new A(); const p = A.prototype.m; console.log(new A().m === p, a.m === p, a.m === new A().m);
