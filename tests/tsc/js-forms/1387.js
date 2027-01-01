const E = require("events"); class W extends E { on() { console.log("no"); return this; } emit() { return false; } } new W().on("a", () => {});
