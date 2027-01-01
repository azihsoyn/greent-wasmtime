// Methods of the prototypes of streams.
const { Writable, Readable, PassThrough } = require("stream"); console.log(typeof Writable.prototype.pipe, typeof Writable.prototype.write, typeof Readable.prototype.pipe, new Readable().pipe !== Writable.prototype.pipe);
