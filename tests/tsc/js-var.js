function f(a) { var a; console.log(a); var a = 3; console.log(a); for (var j = 0; j < 2; j++) { var t = j; } for (var j = 0; j < 1; j++) {} return t + j; } console.log(f(1));
function f(b) { return "second" + b; } console.log(f(2));
for (var i = 0; i < 2; i++) console.log(i);
for (var i = 5; i < 7; i++) console.log(i); console.log(i);
if (i > 3) { var inner = "a"; } console.log(inner); var i = "s"; console.log(i);
