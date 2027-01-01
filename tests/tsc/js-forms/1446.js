const { Transform } = require("stream"); class T extends Transform { constructor() { super(); this._readableState.objectMode = true; } } console.log(new T().readableObjectMode);
