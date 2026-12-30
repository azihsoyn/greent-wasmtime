class C { #s = 1; get #f() { return 6; } set #f(v) { this.#s = v; } m() { this.#f += 1; return this.#s; } } console.log(new C().m());
