const p = { constructor: function Pino() {}, get level() { return this.k; } }; p.k = 3; console.log(p.level, p.constructor.name);
