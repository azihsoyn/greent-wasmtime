function P() { this.p = 1; } P.prototype.hi = function () { return "hi" + this.p; };
require('./inh.js')(C, P); function C() { P.call(this); } console.log(new C().hi(), C.super_ === P);
