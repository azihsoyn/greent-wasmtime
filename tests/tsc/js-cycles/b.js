"use strict";
module.exports = B;
var A = require("./a");
function B() { this.b = 2; }
B.prototype = { isA: function () { return this instanceof A; } };
