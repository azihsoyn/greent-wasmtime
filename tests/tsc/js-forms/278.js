const f = (x) => new Map(x); console.log(f([[1, 2]]), f(new Map([[3, 4]])), f(new Map([[1, 2]]).entries()), f(undefined), f(Object.entries({ a: 1 })), f(new Set([[5, 6]])));
