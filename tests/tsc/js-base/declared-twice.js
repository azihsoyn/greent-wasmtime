function make() { var e = v; e.a = function () { return v(1); }; function v(x) { return "first " + x; } var v = e._v = function (x) { return "second " + x; }, z = 5; return [e, z]; }
const [m, z] = make(); console.log(m(0), m.a(), m._v(2), z);
function w(x) { return "first " + x; } const was = w; var w = function (x) { return "second " + x; }; console.log(w(1), was(1));
function u() { return 1; } var u; console.log(typeof u, u());
if (z) { var g = 3; } function g() {} console.log(g);
