const Q = require("events"); const J = (n) => { class A extends Q.EventEmitter { go() { return n; } } return A; }; const A = J(3); console.log(new A().go());
