module.exports = Readable;
function Stream() {}
require('util').inherits(Readable, Stream);
function Readable(o) { this.r = 3; }
Readable.from = 3;
