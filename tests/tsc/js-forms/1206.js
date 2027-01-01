var o = { v: 3 }; o.__defineGetter__("d", function () { return this.v * 2; }); o.__defineSetter__("d", function (x) { this.v = x; }); console.log(o.d); o.d = 5; console.log(o.d, Object.keys(o));
