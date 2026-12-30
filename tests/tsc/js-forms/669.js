const EE = require("events"); function L() { console.log(this.n); this.n = 6; console.log(this.n); } const k = Object.assign(new EE(), { n: 5 }); k.on("a", L); k.emit("a"); console.log(k.n);
