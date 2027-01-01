function f() { return arguments instanceof Array; } function g() { return typeof arguments + JSON.stringify(arguments) + Object.keys(arguments); } console.log(f(1), g(1, 2));
