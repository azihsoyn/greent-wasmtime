const o = { valueOf() { return BigInt(7); } }; const f = (a, b) => a * b; console.log(f(o, o));
