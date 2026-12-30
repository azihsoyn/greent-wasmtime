const u = Function.prototype.call.bind(Array.prototype.slice); console.log(u([1, 2, 3], 1)); const j = Function.prototype.call.bind(Array.prototype.join); console.log(j([1, 2], "-"));
