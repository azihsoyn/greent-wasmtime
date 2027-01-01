const e = Object.create(SyntaxError.prototype); console.log(e instanceof SyntaxError, e instanceof Error); const P = Object.getPrototypeOf(SyntaxError.prototype); console.log(P === Error.prototype);
