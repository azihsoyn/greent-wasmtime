const o = { ...{ a: 1 }, __proto__: { inh: 1 } }; console.log(o, o.inh); const n = { __proto__: null, ["q" + 1]: 1 }; console.log(n.q1, Object.getPrototypeOf(n), n);
