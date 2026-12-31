"use strict";
module.exports = P;
var L = require("./q");
function P() { this.p = 1; }
P.prototype = Object.create(Object.prototype, { q: { value: function () { return new L(); } } });
