const f = (a: number, b: number) => a + b; console.log(f.call(null, 1, 2), f.apply(null, [1, 2]), f.bind(null, 1)(5), Math.max.apply(null, [1, 5, 3]), Math.max.call(null, 1, 2), f.length);
