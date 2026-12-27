function f(l) { const s = l.sort, p = l.splice; const c = l.concat; s.call(l); p.call(l, 0, 1); return c.call(l, [9]); } console.log(f([3, 1, 2]));
