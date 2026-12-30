const s = Object.prototype.toString, i = "a"[Symbol.iterator](); console.log(s.call("a"[Symbol.iterator]()), s.call(i), i);
