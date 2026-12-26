// The same with getters and prototypes of functions.
const base = { get up() { return this.who.toUpperCase(); } };
const f = () => 1, g = () => 2; f.who = "f"; g.who = "g"; Object.setPrototypeOf(f, base);
for (const x of [f, g]) { x.who += "!"; console.log(x.who, x.up); }
f.who = "last"; console.log(f.up, f.who);
