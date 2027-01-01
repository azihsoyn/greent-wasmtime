const E = require("events"); const o = {}; E.prototype.on.call(o, "x", (v) => console.log("x", v)); console.log(E.prototype.emit.call(o, "x", 1), typeof E.prototype.on);
