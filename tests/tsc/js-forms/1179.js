var o = Object.create({ constructor: 5, k: 1 }); console.log(o.constructor, o.k); var q = Object.create(o); q.constructor = 6; console.log(q.constructor, Object.create(q).constructor);
