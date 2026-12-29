// The only symbol in the types of a file: after a comparison with it, a value is no symbol.
const anything = Symbol("*");
type Query = string | typeof anything | { all: Query[]; boost?: number };

function show(q: Query): string {
  if (q === anything) return "*";
  if (typeof q !== "string") return "(" + q.all.map(show).join(" ") + ")" + (q.boost ?? "");
  return q.toUpperCase();
}
console.log(show(anything), show("a"), show({ all: ["b", anything, { all: [] }], boost: 2 }));

function words(q: string | typeof anything): number {
  return q !== anything ? q.split(" ").length : -1;
}
console.log(words("a b c"), words(anything));

class Search {
  static readonly wild: typeof anything = anything;
  static readonly names = ["x", "y"];
  find(q: string | typeof Search.wild): string[] {
    if (q === Search.wild) return Search.names;
    return Search.names.filter((n) => n === q);
  }
}
const wild: typeof Search.wild = Search.wild;
console.log(new Search().find(wild), new Search().find("y"), new Search().find("z"));

const value: unknown = anything;
console.log(value === anything, typeof value);
export {};
