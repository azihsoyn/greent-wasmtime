console.log(/a+b/.test("xaab"), /^a+b$/.test("xaab"), /a|bc|d/.exec("xxbc"));
const m = /(\d+)-(\d+)(px)?/.exec("w 12-345!");
if (m) { console.log(m[0], m[1], m[2], m[3], m.index, m.length, m[3] === undefined, m[3] ?? "none"); }
console.log(m);
const d = /(?<year>\d{4})-(?<month>\d\d)/.exec("on 2026-12-23");
console.log(d?.groups?.year, d!.groups!.month, d);
console.log("a1b22c333".match(/\d+/g), "abc".match(/\d/g), "a1b22".match(/[a-z](\d)/));
console.log("John Smith".replace(/(\w+)\s(\w+)/, "$2, $1"), "aaa".replace(/a/g, "b"), "x-y-z".replace(/-/g, () => "+"), "abc".replace(/(b)(x)?/, "[$1$2$&$$]"));
console.log("the cat sat".replace(/\b[a-z]/g, (c) => c.toUpperCase()), "k1=v1&k2=v2".replace(/(\w+)=(\w+)/g, (_, k, v) => v + ":" + k), "abc".replace(/b/, (s, at: number) => `${s}${at}`));
console.log("a, b;c  d".split(/[,;\s]+/), "abc".split(/(b)/), "abc".split(/(?:)/), "2026-12-23".split(/-/, 2), "".split(/x/), "xax".split(/x/));
const re = /o/g; let r: RegExpExecArray | null; let at = "";
while ((r = re.exec("foo boo")) !== null) at += r.index + "," + re.lastIndex + ";";
console.log(at, "foo".search(/o/), "foo".search(/z/));
for (const x of "a1b2".matchAll(/([a-z])(\d)/g)) console.log(x[1], x[2], x.index);
console.log([..."a1b2".matchAll(/[a-z]/g)].map((x) => x[0]), /a.c/s.test("a\nc"), /a.c/.test("a\nc"), /^b/m.test("a\nb"), /B/i.test("abc"), /[^x]Y/i.test("ay"));
console.log(/(a*)*b/.test("aaaaaaaaaaaaaaac"), /(?:a|ab)(?:c|bcd)(d*)/.exec("abcd"), /(z)((a+)?(b+)?(c))*/.exec("zaacbbbcac"));
console.log(/(?=(a+))a*b\1/.exec("baaabac"), /(?<!\$)\b\d+/.exec("$42 17"), /(?<=\$)\d+(\.\d+)?/.exec("cost $10.50"), /(.*?)a(?!(a+)b\2c)\2(.*)/.exec("baaabaac"));
console.log(/a{2,3}/.exec("aaaa")![0], /a{2,3}?/.exec("aaaa")![0], /a{2}/.test("a"), /(ab){2,}/.exec("abababx")![0], /x*?y/.exec("xxy")![0], /a{,2}/.test("a{,2}"));
const lit = new RegExp("a/b\\d", "gi"); console.log(lit, String(lit), lit.source, lit.flags, lit.global, new RegExp("["  === "[" ? "x" : "", ""));
try { new RegExp("(a"); } catch (e) { console.log(String(e)); }
try { new RegExp("a**"); } catch (e) { console.log(String(e)); }
try { new RegExp("[b-a]"); } catch (e) { console.log(String(e)); }
console.log(/😀/u.exec("x😀"), /^.$/u.test("😀"), /^.$/.test("😀"), /[😀-😂]/u.test("😁"), "😀a".replace(/./gu, "<$&>"), /\u{1F600}/u.test("😀"));
const st = /foo/y; st.lastIndex = 3; console.log(st.test("barfoo"), st.lastIndex, st.test("barfoo"), st.lastIndex);
const words = "the quick brown the lazy the".match(/\w+/g) ?? []; const count = new Map<string, number>(); for (const w of words) count.set(w, (count.get(w) ?? 0) + 1); console.log(count);
const [, y, mo] = /(\d+)-(\d+)/.exec("2026-12")!; console.log(y.length, mo + "!");
function parse(s: string): { n: number; unit: string } | null { const m = s.match(/^(\d+(?:\.\d+)?)(px|em)?$/); if (!m) return null; return { n: parseFloat(m[1]), unit: m[2] || "none" }; }
console.log(parse("12.5px"), parse("7"), parse("x"));
console.log("camelCaseString".replace(/([A-Z])/g, " $1").toLowerCase(), "  trim ".replace(/^\s+|\s+$/g, ""), "a.b*c".replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
console.log("x".replace(/(?<n>x)/, "$<n>$<n>"), "aBc".replaceAll(/[a-z]/g, "."), /[\w-]+@[\w.]+/.exec("to: a-b@c.de")![0], /\bfoo\b/.test("a foo b"), /[\d.]+/.exec("v1.2.3")![0], /É/i.test("é"));
