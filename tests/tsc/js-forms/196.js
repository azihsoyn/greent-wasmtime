class P { a() { return 1; } b(n) { return n !== this && n.a !== P.prototype.a; } } class Q extends P { a() { return 2; } } console.log(new P().b(new Q()), new P().b(new P()), new Q().b(1));
