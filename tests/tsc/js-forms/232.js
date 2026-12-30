const same = (a, b) => a.constructor === b.constructor; console.log(same(/a/, /b/), same("a", "b"), same(1, "a"), same([], {}), same(new Map(), new Map()));
