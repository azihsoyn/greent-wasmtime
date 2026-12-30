const EE = require("events"); const k = new EE(); k.n = 5; function L() { this.n = (this.n || 0) + 1; } L.call(k); console.log(k.n); k.on("a", L); k.emit("a"); console.log(k.n);
