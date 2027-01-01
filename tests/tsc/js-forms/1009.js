function f(l) { var k = 0; for (var j = 0; j < 2; j++) { k += j; } h(l); function h(l) { for (var i = 0, j = -1; i < 2; i++) { g(1); } function g(v) { l[++j] = v; } } return l; } console.log(f([]));
