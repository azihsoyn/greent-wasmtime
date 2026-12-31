const o = { ["a" + 1]: 1, __proto__: { inh: 1 } }; console.log(o, o.inh);
