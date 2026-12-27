function D(v) { var x = this; x.constructor = D; x.v = v; } function g(x) { var C = x.constructor; C.precision = 9; return C.precision; } D.precision = 3; console.log(g(new D(1)), D.precision);
