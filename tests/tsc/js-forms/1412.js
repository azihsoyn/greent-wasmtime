class N extends Error { get name() { return "Q"; } } console.log(`${new N("x")}`, new N("x").name);
