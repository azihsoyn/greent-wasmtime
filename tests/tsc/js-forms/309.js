function go(xs) { const f = (a, b = 5) => [a, b]; console.log(f(...xs), f(...xs, 9), f(1, ...xs)); } go([1]); go([1, 2]); go([]);
