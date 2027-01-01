const S = require("stream"); class W extends S { pipe() { console.log("no"); } } new W().pipe();
