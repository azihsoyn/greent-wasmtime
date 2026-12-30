const f = (x) => [x.constructor === undefined, typeof x.constructor, x.constructor && 1]; console.log(f(Object.create(null)), f({ constructor: 4 }), f([1]), f(1));
