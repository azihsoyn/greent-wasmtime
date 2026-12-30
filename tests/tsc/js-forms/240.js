const f = performance.now; console.log(typeof f); const m = Math.max.bind(Math); console.log(m(1, 5, 2), JSON.stringify.bind(JSON)([1])); const l = console.log.bind(console); l("x", 1);
