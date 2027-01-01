const p = require("path"); const f = (q, a) => q.resolve(a); console.log(f(p, "/a/../b"), f(p.posix, "/a/../b"));
