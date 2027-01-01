const as = Object.assign.bind(); const c = function config() { return 1; }; as(c, { a: 1 }, { b: 2 }); console.log(c.a, c.b, c());
