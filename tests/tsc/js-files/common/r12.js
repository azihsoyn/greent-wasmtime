module.exports = Readable;
var Duplex;
var Stream = require('./st');
require('util').inherits(Readable, Stream);
function Readable(o) { this.r = this instanceof Duplex; }
Readable.from = 3;
