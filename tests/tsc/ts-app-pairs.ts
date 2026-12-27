const f = (e: { l: number; r: number }) => { const [l, r] = [e.l * 2, e.r * 3]; const g = () => l && r; const h = () => l + r; return g() + h(); }; console.log(f({ l: 1, r: 2 }));
