const as = (t, a) => Object.assign(t, a); const c = [() => 1]; const r = as(c[0], { a: 1 }); console.log(r.a, r());
