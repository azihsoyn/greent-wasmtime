// Callbacks that give one of several object types that the result needs.
type Token = { t: "num"; v: number } | { t: "op"; v: "+" | "*" | "(" | ")" };
const lex = (s: string): Token[] =>
  [...s.matchAll(/\d+|[+*()]/g)].map(([m]) => /\d/.test(m) ? { t: "num", v: +m } : { t: "op", v: m as "+" });
const parse = (ts: Token[]) => {
  let i = 0;
  const peek = () => ts[i];
  const prim = (): number => {
    const t = ts[i++]!;
    if (t.t === "num") return t.v;
    const v = sum();
    i++;
    return v;
  };
  const mul = (): number => { let v = prim(); while (peek()?.v === "*") { i++; v *= prim(); } return v; };
  const sum = (): number => { let v = mul(); while (peek()?.v === "+") { i++; v += mul(); } return v; };
  return sum();
};
console.log(lex("1+(2)"), parse(lex("2*(3+4)+1")));

type Item = { kind: "text"; value: string } | { kind: "count"; value: number } | { kind: "none" };
const words = ["a", "12", ""];
const items: Item[] = words.map(w => {
  if (w === "") return { kind: "none" };
  return Number.isNaN(+w) ? { kind: "text", value: w } : { kind: "count", value: +w };
});
console.log(items);
const more: Item[] = words.flatMap(w => w ? [{ kind: "text", value: w }] : []);
more.push({ kind: "none" });
console.log(more, items.filter(i => i.kind === "count").length);
const of = (ws: readonly string[]): Item[] => { return Array.from(ws, w => w ? { kind: "text", value: w } : { kind: "none" }); };
console.log(of(words));
