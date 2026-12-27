const base = { greet() { return "hi " + this.who; }, get up() { return this.who.toUpperCase(); } }; const f = () => 1; f.who = "f"; Object.setPrototypeOf(f, base); console.log(f.greet(), f.up);
