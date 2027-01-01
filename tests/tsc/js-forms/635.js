const EE = require("events"); class A extends EE { hi() { return "hi"; } } const a = new A(); a.on("x", function (v) { console.log(this.hi()); }); a.emit("x", 1);
