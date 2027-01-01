const Util = require("util"); const enc = new (Util.TextEncoder || TextEncoder)(); console.log(enc.encode("abc")); console.log(Util.TextEncoder === TextEncoder, typeof Util.TextDecoder);
