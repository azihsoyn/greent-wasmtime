function P(c) { "use strict"; if (!(this instanceof P)) return new P(c); this.c = c; } P.prototype.g = function () { return this.c; }; console.log(new P(2).g(), P(3).g());
