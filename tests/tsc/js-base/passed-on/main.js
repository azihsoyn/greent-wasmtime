var Stream = require('./st.js'); require('util').inherits(W, Stream); function W() { Stream.call(this); this.log = []; }
W.prototype.on = function (n, f) { this.log.push(n); return Stream.prototype.on.call(this, n, f); }; W.prototype.emit = function () { return Stream.prototype.emit.apply(this, arguments); };
require('util').inherits(V, W); function V() { W.call(this); } V.prototype.on = function (n, f) { return W.prototype.on.call(this, n + "!", f); };
var w = new W(), v = new V(); w.on('a', function (x) { console.log('a', x); }); w.emit('a', 1); v.on('b', function (x) { console.log('b', x); }); v.emit('b!', 2); console.log(w.log, v.log, v.emit('b'));
