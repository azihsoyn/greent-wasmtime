const p = { constructor: class Pino {}, get level() { return this.k; } }; const o = Object.create(p); o.k = 3; console.log(o.level, o.constructor.name);
