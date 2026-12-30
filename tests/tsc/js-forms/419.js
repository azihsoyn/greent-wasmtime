const e = new Error("a"); Object.assign(e, { get stack() { return "S"; }, code: 1 }); console.log(e.stack, e.code, e.message); e.stack = "T"; console.log(e.stack);
