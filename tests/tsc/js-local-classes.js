(function () { "use strict"; var n = 0; function inc() { n++; } class K { hi() { return n; } } inc(); console.log(new K().hi()); })();
(() => { const a = [1, 2]; class P { constructor(x) { this.x = x; } } console.log(new P(3), a); })();
function make() { class P { constructor(x) { this.x = x; } get() { return this.x; } } return new P(3); } console.log(make().get(), make());
function test() { class A { a() { return 1; } } class B extends A { b() { return this.a() + 1; } } const b = new B(); return b.b(); } console.log(test());
function f1() { class N { v() { return 1; } } return new N().v(); } function f2() { class N { v() { return 2; } } return new N().v(); } console.log(f1(), f2());
(function () { var count = 0; function Shape(n) { this.n = n; count++; } Shape.prototype.area = function () { return 0; }; function Sq(s) { Shape.call(this, "sq"); this.s = s; } Sq.prototype = Object.create(Shape.prototype); Sq.prototype.area = function () { return this.s * this.s; }; var all = [new Sq(2), new Sq(3)]; console.log(all.map(function (x) { return x.area(); }), count, all[0].n); }());
if (true) { class Z { v() { return 9; } } console.log(new Z().v(), new Z()); }
const C1 = class { hi() { return 1; } }; console.log(new C1().hi(), new C1());
