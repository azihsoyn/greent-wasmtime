const p = { constructor: class Pino {}, k: 1 }; console.log(p.constructor.name); const o = Object.create(p); console.log(o.constructor.name);
