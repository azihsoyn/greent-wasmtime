const f = (x) => new Set(x); console.log(f([1, 2]), f("abca"), f(new Set([3])), f(new Map([[1, 2]]).values()), f(undefined), f(null), f(), f([3, 4].values()));
