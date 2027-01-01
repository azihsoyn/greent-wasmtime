class D { } D.prototype.floor = Math.floor; D.prototype.keys = Object.keys; console.log(new D().floor(3.5), new D().keys({ a: 1 }));
