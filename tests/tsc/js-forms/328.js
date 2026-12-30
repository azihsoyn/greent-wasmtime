let n = 0; const it = (function* () { n++; yield 1; n++; yield 2; })(); const f = ([]) => 1; f(it); console.log(n); const g = ([a]) => a; console.log(g(it), n, [...it]);
