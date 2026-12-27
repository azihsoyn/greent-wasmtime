interface C { (): number; step: number } const counter = (): C => { let n = 0; const f = (() => (n += f.step)) as C; f.step = 2; return f; }; const k = counter(); k(); console.log(k(), k.step);
