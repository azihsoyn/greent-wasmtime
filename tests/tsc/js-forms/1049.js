class L { constructor() { this.length = 0; } add(x) { Array.prototype.push.call(this, x); return this; } } const l = new L().add(3).add("b"); console.log(l.length, l[0], l[1]);
