const n = { __proto__: null }; n.x = 1; console.log(n, "toString" in n, n.x); const m = { __proto__: { z: 1 } }; console.log(m.z, m);
