function* f(n) { const r = yield n; return r; } function run(it) { it.next(); return it.next("v"); } console.log(run(f(1)));
