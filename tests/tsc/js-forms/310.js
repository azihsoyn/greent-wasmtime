function go() { let count = 0; const f = (a, b) => { count += a; return b; }; const xs = ["1", 2]; f(...xs); return count; } console.log(go());
