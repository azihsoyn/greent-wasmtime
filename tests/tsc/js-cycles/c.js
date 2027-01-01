"use strict";
module.exports = C;
var A = require("./a"), B = require("./b");
function C(o) { B.call(this); this.o = o; }
C.prototype = Object.create(B.prototype, { who: { value: function () { return this.o.hi(); } } });
