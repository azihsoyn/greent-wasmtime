// Keys of objects that begin with `#`, which are no private fields.
const c = { "#a": 1, b: 2 };
console.log(c, c["#a"], Object.keys(c), Object.entries(c), JSON.stringify(c));
const d = { ...c, e: 3 };
console.log(d, d["#a"], Object.values(d));
const { b, ...rest } = d;
console.log(b, rest);
class P { #x = 1; y = 2; get() { return this.#x; } }
console.log(new P(), new P().get(), Object.keys(new P()), JSON.stringify(new P()));
type Colors = { "#fff": string; "#000"?: string };
const colors: Colors = { "#fff": "white" };
for (const k in colors) console.log(k, colors["#fff"]);
console.log(colors, { "#x": () => 1 }["#x"](), JSON.parse('{"#q":1}'));
