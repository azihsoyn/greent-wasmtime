// More uses: functions as values, unions, classes with patterns, lastIndex.
const swap = (m: string, a: string, b: string): string => b + a;
console.log("ab cd".replace(/(\w)(\w)/g, swap));
class Lexer {
  static readonly TOKEN = /\s*(?:(\d+)|(.))/y;
  private re = /\s*(?:(\d+)|([-+*\/()]))/y;
  constructor(private_: string) { this.text = private_; }
  text: string;
  next(): string | null { const m = this.re.exec(this.text); if (m === null) return null; return m[1] !== undefined ? "num:" + m[1] : "op:" + m[2]; }
}
const lx = new Lexer("12 + 3*(4-5)"); for (let t = lx.next(); t !== null; t = lx.next()) console.log(t);
function esc(s: string): string { return s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c] ?? c); }
console.log(esc('<a href="x">&</a>'));
function find(s: string, p: string | RegExp): number { return typeof p === "string" ? s.indexOf(p) : s.search(p); }
console.log(find("hello", "l"), find("hello", /o/));
const parts = "k: v".match(/(\w+): (\w+)/); if (parts !== null) { const [whole, k, v] = parts; console.log(whole, k, v, parts.slice(1).join("|"), parts.map((x) => x.length)); }
const vals = [..."x=1;y=2".matchAll(/(\w)=(\d)/g)]; console.log(vals.length, Object.fromEntries(vals.map((m) => [m[1], Number(m[2])] as [string, number])));
console.log("2026-12-23".replace(/(\d+)-(\d+)-(\d+)/, (_m, y, m, d) => [d, m, y].join("/")), "a.b.c".split(".").length, "abc".match("b")?.index, "x1y22".replace(/\d+/g, (d) => String(Number(d) * 2)));
let n = 0; const g = /a/g; while (g.test("banana")) n++; console.log(n, g.lastIndex);
console.log(/a/ instanceof RegExp, [/a/g, /b/], { re: /x/i }, String(/[/]\//), new RegExp("\n").source, new RegExp(/a/g, "i").flags);
const m = "foo.bar".match(/(?<first>\w+)\.(?<second>\w+)/); if (m?.groups) { const { first, second } = m.groups; console.log(first, second); }
for (const line of "a=1\nb=2\n".split(/\r?\n/)) { const m = /^(\w)=(.*)$/.exec(line); if (!m) { console.log("skip"); continue; } console.log(m[1], m[2]); }
try { "a".replaceAll(/a/, "b"); } catch (e) { console.log((e as Error).name); }
console.log("aaa".lastIndexOf("a"), "tel: 555-1234".replace(/\d/g, "#"), "ABC".replace(/b/i, "$`|$'"), "x".replace(/x/, "$$1"), "ab".replace(/(a)(b)/, "$2$1$3$0$10"));
console.log("ǅ é É ß".match(/[à-ý]/gi), /^\p{L}+$/.test("p{L}"), "\u2028a".trim().match(/^a/m)?.[0], /\cJ/.test("\n"), /\0/.test("\0"), /[\b]/.test("\b"), /\x41\u0042/.test("AB"));
