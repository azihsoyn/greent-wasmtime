const base = { hi() { return "base"; }, a: 1 }; const c = { hi() { return "own"; }, ...base }; console.log(c.hi());
