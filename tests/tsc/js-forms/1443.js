const { Writable } = require("stream"); const w = new Writable(); w._writableState.objectMode = true; console.log(w.writableObjectMode);
