const p = require("path"); const x = { p: p.posix }; console.log(x.p.resolve("/b/../c"), x.p.sep, typeof p.posix, p.posix === p, Object.keys(p.posix).includes("join"));
