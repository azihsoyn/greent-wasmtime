class X { w(a) { return a + 1; } } class Y extends X { } const y = new Y(); console.log(y.w(1)); Y.prototype.w = function (a) { return "new" + a; }; console.log(y.w(2), new X().w(1));
