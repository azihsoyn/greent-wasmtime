const as = (t, a) => Object.assign(t, ...a); const l = [1, 2]; const r = as(l, [[7], { 1: 8 }]); console.log(l, r === l);
