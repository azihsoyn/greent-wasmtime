class D { } D.prototype.isA = Number.isInteger; console.log(new D().isA(3), new D().isA("a"));
