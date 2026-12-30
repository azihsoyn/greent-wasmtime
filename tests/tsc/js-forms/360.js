class A { m() {} static s() {} } class B extends A {} const all = [A, B]; console.log(all.map((c) => typeof c.prototype), all[0].prototype === A.prototype, all[0].prototype.m === A.prototype.m);
