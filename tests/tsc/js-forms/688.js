const K = Symbol.for("splat"); const i = { a: 1, [K]: ["x", 4] }; const s = i[K] || i.splat || []; console.log(s, i[K].length); const j = Object.assign({}, i); console.log(j[K]);
