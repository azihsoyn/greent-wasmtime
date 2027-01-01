module.exports = Readable;
var Duplex;
var from;
var Stream = require('./st');
require('util').inherits(Readable, Stream);
function Readable(o) { Duplex = Duplex || require('./d9'); if (!(this instanceof Readable)) return new Readable(o); this.r = this instanceof Duplex; Stream.call(this); }
Readable.prototype.read = function () { return "read" + this.r; };
if (typeof Symbol === 'function') {
  Readable.from = function (x, o) { return new Readable(o); };
}
