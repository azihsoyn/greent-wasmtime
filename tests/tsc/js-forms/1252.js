const add = (o, k, v) => { o[k] = v; return o; }; class A { x = 1; } const s = Symbol("q"); const a = add(new A(), s, 3); console.log(Object.getOwnPropertySymbols(a), a[s], a, { ...a });
