const { table, dir } = console; dir({ a: { b: 1 } }); console.log(typeof table, typeof console.trace, console.trace ? "t" : "n", typeof console.groupCollapsed);
