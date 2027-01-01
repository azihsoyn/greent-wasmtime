const { TextEncoder, TextDecoder } = require("util"); const e = new TextEncoder(); console.log(e.encode("ab").length, e.encoding, new TextDecoder("utf-8").encoding, e instanceof TextEncoder);
