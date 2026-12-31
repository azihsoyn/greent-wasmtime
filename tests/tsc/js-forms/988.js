function def(c, ms) { for (const i in ms) c.prototype[i] = ms[i]; return c; } const B = def(function () {}, { hi() { return "hi"; } }); console.log(new B().hi());
