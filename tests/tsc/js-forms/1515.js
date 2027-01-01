const f = (x) => Object.getPrototypeOf(x).isM === true; console.log(f([1]), f(3), f("a"), f({}), f(() => 1), f(new Map()));
