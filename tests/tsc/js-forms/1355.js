const q = {}; const p = { constructor: class Pino {}, get level() { return this.k; } }; Object.setPrototypeOf(p, q); const o = Object.create(p); o.k = 3; q.z = 1; console.log(o.level, o.z);
