console.log(JSON.stringify({ a: 1n, b: [2n] }, (k, x) => (typeof x === "bigint" ? x + "n" : x))); try { JSON.stringify(1n); } catch (e) { console.log(e.message); }
