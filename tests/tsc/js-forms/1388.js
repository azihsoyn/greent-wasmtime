const S = require("stream"); class W extends S.PassThrough { pipe(to, o) { console.log("own"); return super.pipe(to, o); } } const w = new W(); w.pipe(process.stdout); w.end("x\n");
