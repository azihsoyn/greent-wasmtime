const u = require("util"); console.log(new u.TextEncoder().encode("é"), new u.TextDecoder().decode(new Uint8Array([104, 105])));
