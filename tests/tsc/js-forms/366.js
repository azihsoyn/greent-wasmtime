class M extends Map { extra() {} } const p = M.prototype; const k = "get"; console.log("get" in p, k in p, "extra" in p, typeof p.get, "get" in Map.prototype);
