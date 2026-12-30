class J extends Error { name = "J"; constructor(m) { super("o"); this.q = m; Error.captureStackTrace?.(this, J); } } console.log(new J({}).name);
