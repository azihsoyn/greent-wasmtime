const c = ("captureStackTrace" in Error ? Error.captureStackTrace : (..._a) => { }); console.log(typeof c); const o = [Error, 3]; console.log(new o[0]("x").message);
