const S = require("stream").Readable; class W extends S { pipe() { console.log("no"); } _read() {} } new W().pipe();
