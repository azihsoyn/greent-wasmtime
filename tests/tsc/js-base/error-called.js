// `Error.call(this)` makes another error.
function E2(m) { Error.call(this, m); } E2.prototype = Object.create(Error.prototype); const x = new E2("x"); console.log([x.message], x instanceof Error, Object.keys(x));
