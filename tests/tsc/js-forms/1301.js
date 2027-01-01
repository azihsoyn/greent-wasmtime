const Q = require("events"); var J = () => { class B extends Q.EventEmitter { go() { return 1; } } return new B(); }; console.log(J().go());
