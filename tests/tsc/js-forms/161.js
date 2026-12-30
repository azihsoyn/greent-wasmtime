class P { get k() { return 7; } m() { return 8; } } function r(x) { return x["k"]; } console.log(r(new P()), r({ k: 1 }));
