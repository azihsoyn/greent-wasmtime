const base = { greet() { return "hi " + this.who; } }; const o = { who: "o" }; Object.setPrototypeOf(o, base); console.log(o.greet());
