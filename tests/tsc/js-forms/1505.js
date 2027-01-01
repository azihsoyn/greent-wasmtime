class D { } D.prototype.isArray = Array.isArray; console.log(new D().isArray(3), new D().isArray([1]));
