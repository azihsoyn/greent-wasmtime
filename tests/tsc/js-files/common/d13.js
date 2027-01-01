module.exports = Duplex;
var Readable = require('./r13');
var Writable = require('./w13');
require('util').inherits(Duplex, Readable);
{ var keys = Object.keys(Writable.prototype); for (var v = 0; v < keys.length; v++) { var method = keys[v]; if (!Duplex.prototype[method]) Duplex.prototype[method] = Writable.prototype[method]; } }
function Duplex(o) { if (!(this instanceof Duplex)) return new Duplex(o); Readable.call(this, o); Writable.call(this, o); this.d = 2; }
