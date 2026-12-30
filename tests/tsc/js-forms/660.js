const EE = require("events"); function l() { this.n = (this.n || 0) + 1; } const k = Object.assign(new EE(), { n: 5 }); l.call(k); console.log(k.n);
