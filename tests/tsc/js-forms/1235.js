"use strict"; var a = 1, K = Symbol("k"), q = class { [K](t) { return t + 1; } go() { return this[K](2); } }; console.log(new q().go(), a);
