const EE = require("events"); const e = new EE(); try { e.on("a", 1); console.log("ok"); } catch (x) { console.log(x.name, x.code, x.message); }
