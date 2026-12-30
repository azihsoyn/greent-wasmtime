function f() { return arguments.length; } const g = (a) => f.apply(null, a); console.log(g(undefined), g(null), g([1, 2]));
