"use strict";
module.exports = A;
var B = require("./b");
var C = require("./c");
function A() { B.call(this); this.a = 1; }
A.prototype = Object.create(B.prototype, { hi: { value: function () { return this.a + this.b; } }, mk: { value: function () { return new C(this); } } });
