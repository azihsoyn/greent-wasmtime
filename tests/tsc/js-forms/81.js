function over(f, t) { return function (a) { return f(t(a)); }; } var g = over(Object.getPrototypeOf, Object); console.log(g({}) === Object.prototype, g([]) === Array.prototype);
