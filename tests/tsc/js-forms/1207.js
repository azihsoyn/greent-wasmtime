function A() { this.v = 1; } A.prototype.__defineGetter__("w", function () { return this.v + 1; }); console.log(new A().w); var a = new A(); a.__defineGetter__("z", () => 9); console.log(a.z);
