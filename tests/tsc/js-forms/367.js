class M extends Map { extra() {} } const p = M.prototype; console.log(typeof p.get, typeof p.extra);
