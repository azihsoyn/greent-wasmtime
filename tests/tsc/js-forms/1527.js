var A = (function () { var B = function C() { this.x = 1; }; B.prototype.g = function () { return 1; }; return B; })(); console.log(new A(), new A().g(), A.name);
