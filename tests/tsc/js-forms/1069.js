class A {} class B {} function set(o, v) { o.k = v; o[v.name] = v; } const o = {}; set(o, A); set(B, A); console.log(o.k === A, o.A === A, B.k === A);
