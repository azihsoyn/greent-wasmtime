const o = { a: 1 }; Object.setPrototypeOf(o, { toJSON() { return "x"; } }); const f = (x) => JSON.stringify(x); console.log(typeof o.toJSON, f(o), JSON.stringify([o]), JSON.stringify({ o }));
