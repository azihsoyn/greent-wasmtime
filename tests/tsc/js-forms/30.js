const q = [5, 6]; const p = q.push; function g(x) { const s = x.slice; return [s.call([7, 8], 1), s === x.slice]; } console.log(g(q), typeof p);
