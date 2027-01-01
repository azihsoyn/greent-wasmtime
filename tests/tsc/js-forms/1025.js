const o = { __proto__: { inh: 1 }, "b-c": 2 }; console.log(o, o.inh); for (const k in o) console.log(k);
