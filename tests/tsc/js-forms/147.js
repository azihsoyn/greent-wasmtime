const f = (a) => a; Object.defineProperty(f, "length", { value: 4, configurable: true }); Object.defineProperty(f, "name", { value: "q" }); console.log(f.length, f.name, f(1));
