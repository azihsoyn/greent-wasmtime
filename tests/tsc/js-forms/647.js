class J extends Error { name = "J"; constructor(m) { if (typeof m === "string") super(m); else super("o"); } } console.log(new J({}).name, new J("x").message);
