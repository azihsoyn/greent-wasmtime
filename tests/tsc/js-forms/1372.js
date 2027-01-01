const b = require("buffer"); console.log(b.kMaxLength, b.constants.MAX_STRING_LENGTH, b.kStringMaxLength, b.INSPECT_MAX_BYTES); const { constants } = require("node:buffer"); console.log(constants);
