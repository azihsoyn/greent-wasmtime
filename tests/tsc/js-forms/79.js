var p = Function.prototype, t = p.toString; console.log(typeof t.call(Math.max), /native code/.test(t.call(Object.prototype.hasOwnProperty)));
