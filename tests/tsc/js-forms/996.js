class D extends Date { constructor(...a) { super(...a); } setTime(_t) { Date.prototype.setTime.apply(this, arguments); return +this; } } const d = new D(5); console.log(d.setTime(9), d.getTime());
