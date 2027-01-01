const p = require("path"); const f = (q, a) => q.resolve(a); console.log(f(p.posix, "/a/../b"));
