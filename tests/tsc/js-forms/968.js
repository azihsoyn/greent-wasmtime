const isA = Array.isArray; function f() { return isA(arguments); } const o = { is: Array.isArray }; function g() { return o.is(arguments); } console.log(f(1), g(1));
