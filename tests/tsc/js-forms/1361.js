const p = Object.defineProperty({ toString: 3 }, "k", { get() { return 4; } }); console.log(p.k);
