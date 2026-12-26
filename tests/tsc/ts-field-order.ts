// The order of the fields is that of the literals, not of the type.
interface P { x: number; y: number; name?: string }
const p: P = { y: 1, x: 2 };
console.log(p, Object.keys(p), JSON.stringify(p));
for (const k in p) console.log(k);
const q: P = { name: "q", ...p, x: 3 };
console.log(q.x + q.y, q.name);
interface Tree { value: number; right?: Tree; left?: Tree }
const leaf = (value: number): Tree => ({ value });
const t: Tree = { value: 1, left: leaf(0), right: leaf(2) };
console.log(t, JSON.stringify(t));
type Dto = { id: number; tags: string[]; by?: string };
const whole = (o: Partial<Dto>): Dto => ({ tags: [], ...o, id: 1 });
console.log(whole({}), JSON.stringify(whole({ id: 4, by: "me" })));
// Values are computed in the order of the source.
const log: string[] = [];
const say = (s: string) => { log.push(s); return s.length; };
interface Three { a: number; b: number; c: number }
const three: Three = { c: say("ccc"), a: say("a"), b: say("bb") };
console.log(log.join(), three, Object.entries(three));
class Holder { at: P; constructor(at: P) { this.at = at; } }
console.log(new Holder({ y: 5, x: 6 }), new Holder(p).at === p);
const big: Three = { c: 2 ** 31, a: -0, b: 0.5 };
console.log(big, Object.values(big));
interface Late { id: number; meta?: string; tags: string[] }
const parse = (s: string): Late => { const o = JSON.parse(s) as Partial<Late>; return { tags: [], ...o, id: 7 }; };
console.log(parse('{"id":1,"meta":"m"}'));
