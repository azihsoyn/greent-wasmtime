function over(f, t) { return function (a) { return f(t(a)); }; } var k = over(Object.keys, Object); console.log(k({ a: 1 }), k("ab"));
