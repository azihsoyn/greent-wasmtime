function def(c, ms) { for (const i in ms) c.prototype[i] = ms[i]; return c; } const B = def(function () { this.a = 1; }, { hi: function () { return "hi" + this.a; } }); console.log(new B().hi());
