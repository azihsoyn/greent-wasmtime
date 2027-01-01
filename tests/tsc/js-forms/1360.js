const p = Object.defineProperty({ constructor: 3 }, "k", { get() { return 4; } }); console.log(p.k);
