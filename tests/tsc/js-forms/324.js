class C { #s; get #f() { return 6; } set #f(v) { this.#s = v; } m() { return [this.#f <<= 4, this.#s, this.#f += 1, this.#s, this.#f++, this.#s]; } } console.log(new C().m());
