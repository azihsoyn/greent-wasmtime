const f = (x) => typeof x.constructor === "function" && x.constructor.name; console.log(f([1]), f({}), f(new Map()), f("a"));
