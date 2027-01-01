// Static fields run when all methods are there.
function f(n) { class P { static a = n; static b = P.a + 1; static c = this.b + 1; static d = P.e(); static e() { return P.c; } } return P; } console.log(f(1).d, f(5).d, Object.keys(f(1)));
