class Map { a = 4 }; console.log(new Map(), Object.keys(new Map()), new Map().a); const f = (x) => x.a; console.log(f(new Map()), Object.prototype.toString.call(new Map()));
