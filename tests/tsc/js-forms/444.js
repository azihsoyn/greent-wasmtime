const o = new Object(); o.x = 1; const g = (o, k) => { o[k] = 1; }; g(o, "z"); console.log(o); const O = Object; const p = new O(); g(p, "y"); console.log(p);
