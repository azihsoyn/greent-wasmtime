// Enums of a compiled file, whose members are literals for TypeScript.
import { E, N, look, Root } from "./js/enums.mjs";
const t: string = "root";
console.log(t === E.Root, E.Tag, N.B, look(2), Root);
console.log(Object.keys(E), Object.values(N), E, N);
for (const k in E) console.log(k);
type Item = { type: "root"; n: number } | { type: "tag"; name: string };
const show = (i: Item): string => {
  switch (i.type) {
    case E.Root: return "root " + (i.n + 1);
    case E.Tag: return "tag " + i.name;
  }
};
console.log(show({ type: "root", n: 1 }), show({ type: "tag", name: "a" }));
