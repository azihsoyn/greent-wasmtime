const EE = require("events"); const e = new EE(); e.n = 5; console.log("n" in e, "on" in e, "zz" in e, Object.keys(e).includes("n"), e.hasOwnProperty("n")); delete e.n; console.log(e.n);
