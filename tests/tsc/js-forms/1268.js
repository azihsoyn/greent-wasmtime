const u = require("url"); const o = { u, p: require("path") }; console.log(o.p.basename("/x/y"), typeof o.u.fileURLToPath);
