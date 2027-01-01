const EE = require("events"); const e = new EE(); for (const v of [1, null, undefined, "x", {}]) { try { e.on("a", v); console.log("ok"); } catch (x) { console.log(x.name, x.code, x.message); } }
