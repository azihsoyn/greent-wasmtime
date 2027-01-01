// `instanceof` of a class that is missing here.
function f(x) { return x instanceof Response || x instanceof ArrayBuffer; } console.log(f(new Map()));
