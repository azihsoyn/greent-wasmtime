// `JSON.parse(s) as T`, which reads the type from the text at once.
type Row = { id: number; name: string; tags: string[]; ok: boolean; v?: number; note?: string | null };
const show = (r: Row): string => [r.id, r.name, r.tags.join("+"), r.ok, r.v, r.note].join("|");
const row = (s: string): Row => JSON.parse(s) as Row;
console.log(show(row('{"id":1,"name":"a","tags":["x","y"],"ok":true,"v":0.5,"note":"n"}')));
// In another order, with spaces, without what is optional.
console.log(show(row(' {\n "ok" : false , "tags" : [ ] ,\t"name":"b" , "id" : -12.5e1 } ')));
console.log(show(row('{"note":null,"ok":true,"id":3,"tags":["\\u0041\\n"],"name":"c\\"d"}')));
// Names that the type does not have, a name with an escape, and one twice.
console.log(show(row('{"x":{"id":9,"y":[1,{"z":null}]},"id":4,"q":"]}","name":"e","tags":[],"ok":true,"w":[]}')));
console.log(show(row('{"\\u0069d":5,"name":"f","tags":[],"ok":true}')));
console.log(show(row('{"id":5,"id":6,"name":"g","name":"h","tags":["1"],"tags":["2"],"ok":true}')));
const rows: Row[] = JSON.parse('[{"id":1,"name":"a","tags":[],"ok":true},{"id":2,"name":"b","tags":["t"],"ok":false,"v":-0}]');
console.log(rows.length, rows.map(show), Object.is(rows[1].v, -0), JSON.stringify(rows));
type Tree = { value: number; left: Tree | null; right: Tree | null; more?: Tree[] };
const tree = JSON.parse('{"value":1,"left":{"value":2,"left":null,"right":null},"right":{"value":3,"left":null,"right":null,"more":[{"value":4,"left":null,"right":null}]}}') as Tree;
const sum = (t: Tree | null): number => t === null ? 0 : t.value + sum(t.left) + sum(t.right) + (t.more ?? []).reduce((a, b) => a + sum(b), 0);
console.log(sum(tree), JSON.stringify(tree));
let deep = '{"value":1,"left":null,"right":null}';
for (let i = 0; i < 200; i++) deep = '{"value":1,"right":null,"extra":0,"left":' + deep + "}";
console.log(sum(JSON.parse(deep) as Tree));
type Mixed = { a: number | string; b: (number | null)[]; c: Record<string, number>; d: [number, string]; e: unknown; f: "x" | "y"; g: number[][] };
const m = JSON.parse('{"a":"1","b":[1,null,2],"c":{"k":1,"l":2},"d":[1,"z"],"e":{"any":[1]},"f":"y","g":[[1,2],[],[3]]}') as Mixed;
console.log(m.a, m.b, m.c.k + m.c.l, m.d[0], m.d[1], JSON.stringify(m.e), m.f, m.g, (JSON.parse('{"a":7,"b":[],"c":{},"d":[0,""],"e":null,"f":"x","g":[]}') as Mixed).a);
function load<T>(s: string): T { return JSON.parse(s) as T; }
console.log(load<number[]>("[1,2.5,-3e2]"), load<{ p: { q: string }[] }>('{"p":[{"q":"r"}]}').p[0].q, load<string[]>("[]").length, load<Row | null>("null"));
const take = (r: { n: number }[]): number => r.length;
console.log(take(JSON.parse('[{"n":1},{"n":2}]')));
// The errors are the same.
for (const s of ["", "{", "[", '{"id":1', '{"id":1,}', '{"id":1 "name":2}', '{"id":01}', '{"id":1,"name":"a","tags":[],"ok":true} x', '{"id":-}', '{"id":1.}', '{"id":tru}', "{'id':1}", '{"id":"\n"}', '{"id":1,"name":"a\\x"}'])
  try { console.log(show(row(s))); } catch (e) { console.log((e as Error).name, (e as Error).message); }
// Fields that hold integers until the text has something else.
type P = { n: number };
const p: P = { n: 1 };
p.n += 2;
const q = JSON.parse('{"n":0.25}') as P;
console.log(p.n, q.n, q.n * 4);
