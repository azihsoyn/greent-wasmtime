function mk() { const f = (x) => x + f.by; f.by = 1; Object.defineProperty(f, "double", { get: () => f.by * 2 }); return f; } const m = mk(); m.by = 4; console.log(m(1), m.double);
