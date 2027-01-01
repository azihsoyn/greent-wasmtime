function f() { return Object.prototype.toString.call(arguments); } console.log(f(1), Object.prototype.toString.call([]));
