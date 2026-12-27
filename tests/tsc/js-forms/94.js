function make(a, b) { function X(v) { this.v = v + a; this.b = b; } X.make = make; return X; } var a = 5; var Y = make(a); a = 6; console.log(new Y(1));
