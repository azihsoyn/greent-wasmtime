const Q = require("events"); var J = () => { class B extends Q.EventEmitter { go() { return 1; } } return B; }; const A = J(); console.log(new A().go());
