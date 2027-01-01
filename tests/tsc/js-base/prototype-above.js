const P = Object.getPrototypeOf(SyntaxError.prototype); console.log(P === Error.prototype, P === null, typeof P.constructor, P.constructor === Error, P.constructor.name);
