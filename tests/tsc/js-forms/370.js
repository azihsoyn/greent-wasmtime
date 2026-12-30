class M extends Map { extra() {} } console.log(Object.getOwnPropertyNames(Object.getPrototypeOf(M.prototype)).length > 5);
