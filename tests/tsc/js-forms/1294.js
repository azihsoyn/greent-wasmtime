const { constants: { errno: { EEXIST, EINVAL } } } = require("os"); console.log(EEXIST, EINVAL);
