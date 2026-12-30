const EE = require("events"); const k = Object.assign(new EE(), { n: 5 }); k.on("a", function () { this.n = 9; }); k.emit("a"); console.log(k.n);
