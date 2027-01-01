const { Writable } = require("stream"); const w = new Writable(); const s = w._writableState; s.objectMode = true; console.log(w.writableObjectMode);
