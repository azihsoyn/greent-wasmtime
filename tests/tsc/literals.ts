// Getters and setters of object literals, and tagged templates.
const o = { a: 1, get b(): number { return this.a + 1; }, set b(v: number) { this.a = v; }, get c() { return "c" + this.a; } }; o.b = 5; o.b += 2; console.log(o.b, o.c, o.a, Object.keys(o), JSON.stringify(o)); o.b++; console.log(o.b, o.a);
function counter() { let n = 0; return { get value(): number { return n; }, inc(): void { n++; } }; } const k = counter(); k.inc(); k.inc(); console.log(k.value);
console.log(String.raw`\n${1 + 1}\t`); function tag(s: TemplateStringsArray, ...v: (string | number)[]): string { return s.map((x, i) => x + (i < v.length ? "<" + v[i] + ">" : "")).join(""); } console.log(tag`a${1}b${"x"}c`);
