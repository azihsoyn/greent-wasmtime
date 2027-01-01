function f() { var Rt = class { z = 1; }; var R = class { g() { return new Rt(); } }; return R; } console.log(new (f())().g());
