const f = (x) => x; const p = f(Map.prototype); console.log("get" in p, "has" in p, Object.getOwnPropertyNames(p).includes("get"));
