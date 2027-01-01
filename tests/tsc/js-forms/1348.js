const E = require("events"); const o = Object.assign({}, E.prototype); o.on("x", (v) => console.log("x", v)); o.emit("x", 1);
