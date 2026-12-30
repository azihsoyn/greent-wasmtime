const EE = require("events"); class A extends EE { hi() { return "hi"; } } const a = new A(); a.on("x", function (v) { const me = this; console.log(me.hi()); }); a.emit("x", 1);
