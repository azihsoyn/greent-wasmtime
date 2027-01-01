const v = Symbol.prototype.valueOf; const c = (x) => Object(v.call(x)); console.log(c(Symbol.iterator) === Symbol.iterator, typeof c(Symbol.iterator));
