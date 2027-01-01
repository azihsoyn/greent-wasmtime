const E = require("events"); function f(x) { return x.once; } console.log(typeof f(E), typeof E, typeof (E || {}).EventEmitter);
