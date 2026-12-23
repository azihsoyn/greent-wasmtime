const o = Object.create({ hi() { return this.n; } }); o.n = 4; console.log(o.hi());
