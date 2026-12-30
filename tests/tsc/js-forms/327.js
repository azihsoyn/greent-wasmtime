const c = { s: 0, get f() { return 6; }, set f(v) { this.s = v; } }; console.log(c.f <<= 4, c.s, c.f += 1, c.s, c.f++, c.s, c.f ||= 9, c.s, c.f &&= 2, c.s);
