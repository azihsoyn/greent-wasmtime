module.exports = Readable;
var Stream = require('stream');
require('util').inherits(Readable, Stream);
function Readable(o) { this.r = 3; }
Readable.from = 3;
