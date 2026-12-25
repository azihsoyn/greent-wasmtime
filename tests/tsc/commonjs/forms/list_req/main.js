const all = [require("./b"), require("./c")];
console.log(all.map((m) => m.g()), Object.keys({ b: require("./b") }));
