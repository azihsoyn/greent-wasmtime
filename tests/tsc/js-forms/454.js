class E { off(n) { n = [n]; return n; } } const e = new E(); for (const k of Reflect.ownKeys(E.prototype)) if (k !== "constructor") { const f = e[k]; console.log(f.call(e, 1)); }
