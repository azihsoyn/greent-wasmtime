const o = { a: [1] }; (o.a)[0] = 3; (o.b) = 4; (o["c"]) = 5; let q; (q) = 6; ((o.d)) = 7; (o.b) += 1; (o.c)++; console.log(o, q);
class C { set(p, k, v) { /** x */ (p[k]) = v; return (p[k]); } } console.log(new C().set(o, "e", 9), o);
