const f = (x) => x && x.constructor && typeof x.constructor.isBuffer === "function" && x.constructor.isBuffer(x); console.log(f([1]), f({}), f(Buffer.from("a")), f("a"), f(null));
