const l = { length: 1, 0: 5 }; Array.prototype.push.call(l, 7, 8); console.log(l.length, l[2]); function add(o, x) { [].push.call(o, x); return o; } console.log(add({ length: 0 }, 3));
