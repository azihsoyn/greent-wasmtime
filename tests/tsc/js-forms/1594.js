const o = { a: 1 }; Object.setPrototypeOf(o, { toJSON() { return "x"; } }); console.log(JSON.stringify(o));
