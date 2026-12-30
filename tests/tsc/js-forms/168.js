const o = { forEach: 1, map() { return "own"; } }; const f = (x) => [typeof x.forEach, typeof x.map, x.map ? "y" : "n"].join(); console.log(f(o), f({}), f([].entries()));
