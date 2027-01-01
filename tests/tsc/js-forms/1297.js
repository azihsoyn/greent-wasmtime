const Q = require("events"); var J = (w) => { class A extends Q.EventEmitter { go() { return 1; } } w.A = A; }; const w = {}; J(w); console.log(new w.A().go());
