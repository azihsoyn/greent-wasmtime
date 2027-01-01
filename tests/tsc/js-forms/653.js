const EE = require("events"); const e = new EE(); e.n = 5; e.n++; console.log(e.n, "n" in e, e.zz);
