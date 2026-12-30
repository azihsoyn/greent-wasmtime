function A() {} A.prototype.h = function () { return 1; }; var a = new A(), l = [a.h]; console.log(l.indexOf(a.h), a.h === A.prototype.h, new A().h === a.h);
