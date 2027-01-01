const sl = Function.call.bind(Array.prototype.slice), ts = Function.call.bind(Object.prototype.toString); console.log(sl([1, 2, 3], 1), ts([]), ts(null));
