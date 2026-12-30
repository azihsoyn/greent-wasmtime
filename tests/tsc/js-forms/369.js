class M { extra() {} } console.log("extra" in M.prototype, M.prototype); console.log(Object.keys(M.prototype), Map.prototype instanceof Object, JSON.stringify(M.prototype));
