const f = (a) => a; Object.defineProperty(f, "x", { value: 3 }); console.log(f.x, Object.keys(f), f.name, Object.getOwnPropertyDescriptor(f, "x"));
