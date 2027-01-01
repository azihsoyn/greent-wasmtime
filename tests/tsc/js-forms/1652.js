const EE = require("events"); const e = new EE(); const f = (v) => { try { e.on("a", v); console.log(e.listeners("a")); } catch (x) { console.log(x.name, x.code, x.message); } }; f(5);
