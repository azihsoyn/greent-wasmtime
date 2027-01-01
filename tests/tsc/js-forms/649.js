const { Writable } = require("stream"); const s = new Writable(); s._write = function (c, e, n) { console.log("w", String(c)); n(); }; s.write("a");
