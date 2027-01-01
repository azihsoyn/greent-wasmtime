const p = { constructor: 3, get level() { return this.k; } }; p.k = 3; console.log(p.level, p.constructor);
