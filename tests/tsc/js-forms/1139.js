var Base = function Base(o) { this.o = o; }; var BR = Base; var BRp = BR.prototype; BRp.init = function () { return this.o; }; console.log(new BR(3).init(), new Base(2).init(), BR === Base);
