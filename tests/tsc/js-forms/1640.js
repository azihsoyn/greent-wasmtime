const as = (t, ...a) => Object.assign(t, ...a); const c = function config() { return 1; }; as(c, { a: 1 }); console.log(c.a);
