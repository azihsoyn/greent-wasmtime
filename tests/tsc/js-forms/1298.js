const Q = require("events"); var J = () => { class A extends Q.EventEmitter { go() { return 1; } } return A; }; const A = J(); console.log(new A().go());
