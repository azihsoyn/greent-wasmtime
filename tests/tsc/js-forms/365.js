class M extends Map { extra() {} } console.log(Object.getOwnPropertyNames(M.prototype), "get" in M.prototype, typeof M.prototype["set"]);
