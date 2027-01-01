class D { } D.prototype.isA = Array.isArray; console.log(new D().isA(3), new D().isA(3, 4));
