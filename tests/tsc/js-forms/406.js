const o = { valueOf() { return BigInt(7); } }; console.log(o + BigInt(1), o > BigInt(3));
