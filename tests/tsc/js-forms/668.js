const EE = require("events"); function L() { this.n = (this.n || 0) + 1; } const k = Object.assign(new EE(), { n: 5 }); k.on("a", L); k.emit("a"); console.log(k.n);
