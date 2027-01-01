"use strict";
module.exports = Q;
var P = require("./p");
var u = [1].map((x) => x + 1);
function Q() { P.call(this); this.u = u; }
Q.prototype = Object.create(P.prototype, { z: { value: function () { return this.p + u[0]; } } });
