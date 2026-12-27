type N = { v: number; next: () => N }; const mk = (): N => { const o = { v: 1, next: () => o } as N; return o; }; console.log(mk().next().v);
