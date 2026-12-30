class P { get k() { return 7; } m() { return 8; } } function r(x) { return x["m"]; } console.log(typeof r(new P()), typeof r({ k: 1 }), "m" in new P());
