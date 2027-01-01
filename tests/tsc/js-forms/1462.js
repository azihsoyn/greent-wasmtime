function f() { class R { g() { return h; } } let h = class { z = 1; }; if (!h) h = 3; return new R().g(); } console.log(f().name, f());
