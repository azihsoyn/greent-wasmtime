class Pino {} const p = { constructor: Pino, get level() { return this.k; } }; p.k = 3; console.log(p.level, p.constructor === Pino);
