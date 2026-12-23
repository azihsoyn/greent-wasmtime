// `console.group`, `table`, `count`, `assert` and `dir`.
console.group("g", 1); console.log("a\nb", { x: 1 }); console.group(); console.info(2); console.groupEnd(); console.log("%d%%", 5); console.groupEnd(); console.log("out");
console.table([{ a: 1, b: "x" }, { a: 2, c: true }]); console.table([1, "q"]); console.table({ r: { v: 1 }, s: { v: [1] } }); console.table([[1, 2], [3, 4]]); console.table(5);
console.count(); console.count("k"); console.count(); console.countReset(); console.count(); console.assert(1 < 2, "no");
console.dir({ a: { b: { c: { d: 1 } } } }, { depth: null }); console.dir({ a: { b: { c: { d: 1 } } } }); console.dir("s"); console.dir({ a: { b: 1 } }, { depth: 0 });
