function A() { this.x = 1; } A.prototype = Object.create(Object.prototype); A.prototype.hi = function () { return this.x; }; const a = new A(); console.log(a.hi());
