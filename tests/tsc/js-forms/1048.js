const o = { length: 0, push: [].push, pop: Array.prototype.pop }; o.push(1, 2); console.log(o.length, o[1], o.pop(), o.length);
