module.exports = Writable;
var Duplex;
var Stream = require('./st');
require('util').inherits(Writable, Stream);
function Writable(o) { Duplex = Duplex || require('./d10'); var isD = this instanceof Duplex; if (!isD && !(this instanceof Writable)) return new Writable(o); this.w = 1; Stream.call(this); }
Writable.prototype.write = function () { return "write" + this.w; };
