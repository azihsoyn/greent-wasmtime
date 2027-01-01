const p = { constructor: function Pino() {}, k: 1 }; console.log(p.constructor.name); const f = (x) => x.constructor.name; console.log(f(p), f({}), f([]), f({ constructor: { name: "zz" } }));
