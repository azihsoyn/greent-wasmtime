const f = (o, k) => k in o; const o = { get x() { return 1; }, set y(v) {} }; console.log(f(o, "x"), f(o, "y"), f(o, "z"), o.hasOwnProperty("y"));
