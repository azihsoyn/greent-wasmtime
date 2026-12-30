const f = function (a, b) { return a; }; Object.defineProperties(f, { name: { value: "g" }, length: { value: 7 } }); console.log(f.name, f.length, f(1));
