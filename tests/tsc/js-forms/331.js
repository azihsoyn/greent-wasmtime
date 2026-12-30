class C { #s = 1; get #f() { return 6; } set #f(v) { this.#s = v; } m() { this.#f = 2; return [this.#s, this.#f]; } } console.log(new C().m());
