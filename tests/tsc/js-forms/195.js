class P { a() { return 1; } b() { return this.a === P.prototype.a && this.b === P.prototype.b; } } class Q extends P { a() { return 2; } } console.log(new P().b(), new Q().b(), new Q().a());
