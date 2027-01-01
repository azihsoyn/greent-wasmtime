module.exports = Writable;
var Stream = require('./st');
require('util').inherits(Writable, Stream);
var Duplex;
function Writable(options) { Duplex = Duplex || require('./d23'); var isD = this instanceof Duplex; if (!isD && !(this instanceof Writable)) return new Writable(options);
  if (options) { if (typeof options.write === 'function') this._write = options.write; }
  Stream.call(this); }
Writable.prototype.write = function (c) { doWrite(this, c); };
function doWrite(stream, c) { stream._write(c, 1, function () { console.log("done"); }); }
Writable.prototype._write = function (chunk, encoding, cb) { cb(new Error('_write()')); };
Writable.prototype._writev = null;
