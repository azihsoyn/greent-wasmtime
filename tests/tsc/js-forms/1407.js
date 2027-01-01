class N extends Error { get name() { return "Q"; } } console.log(new N("x").name, String(new N("x")), Object.keys(new N("x"))); console.log(new N("z").stack.split("\n")[0]);
