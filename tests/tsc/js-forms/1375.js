class R {} const f = (c) => c.W; const g = () => { R.W = (x) => x + 1; }; g(); console.log(f(R)(2), R.W(3)); for (const k in R) console.log(k);
