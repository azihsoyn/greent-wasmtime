const e = new Error("a"); Object.defineProperty(e, "extra", { get() { return this.message + "!"; } }); console.log(e.extra);
