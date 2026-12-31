function A() { this.x = 1; } A.prototype = Object.create(Object.prototype, { hi: { value: function () { return this.x; } } }); const a = new A(); console.log(a.hi());
