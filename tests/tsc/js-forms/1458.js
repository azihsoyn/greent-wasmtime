function f() { var R = class { g() { return new Rt(); } }; var Rt = class { z = 1; }; return [R, Rt]; } const [a, b] = f(); console.log(a.name, b.name, new b(), new a().g().constructor.name);
