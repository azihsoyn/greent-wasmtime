const u = require("util"); const d = u.debuglog("stream"); d("x %d", 1); console.log(d.enabled, typeof d, u.debug === u.debuglog);
