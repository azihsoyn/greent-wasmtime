const Q = require("events"); var J = () => { class B extends Q.EventEmitter { go() { return 1; } } return B; }; console.log(new (J())().go());
