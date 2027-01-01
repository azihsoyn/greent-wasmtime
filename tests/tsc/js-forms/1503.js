const isArray = Array.isArray; class D { } D.prototype.isA = isArray; console.log(new D().isA(3), new D().isA([1]));
