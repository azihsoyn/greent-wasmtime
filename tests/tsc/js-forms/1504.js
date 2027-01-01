const isArray = Array.isArray; class D { } D.prototype.isArray = isArray; console.log(new D().isArray(3), new D().isArray([1]));
