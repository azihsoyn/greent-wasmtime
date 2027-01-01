const Q = require("events"); var J = (w) => { class A extends Q.EventEmitter { } w.A = A; }; const w = {}; J(w); console.log(new w.A() instanceof Q.EventEmitter);
