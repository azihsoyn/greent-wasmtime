// What a test or a store tells of `o[k]`, where `k` is a variable.
const groups: { ok?: string[]; err?: string[] } = {};
const which = "ok" as "ok" | "err";
if (groups[which]) groups[which].push("never");
if (!groups[which]) groups[which] = [];
groups[which].push("v");
console.log(groups);

function group(es: [string, number][]) {
  const by: { [k: string]: number[] | undefined } = {};
  for (const [k, n] of es) {
    by[k] ??= [];
    by[k].push(n);
  }
  return by;
}
console.log(group([["a", 1], ["b", 2], ["a", 3]]));

class Bus {
  hs: Record<string, ((n: number) => void)[] | undefined> = {};
  on(k: string, f: (n: number) => void) {
    if (!this.hs[k]) this.hs[k] = [];
    this.hs[k].push(f);
    return this;
  }
  emit(k: string, n: number) {
    if (this.hs[k]) for (const f of this.hs[k]) f(n);
  }
}
const b = new Bus().on("a", (n) => console.log(n)).on("a", (n) => console.log(n + 1));
b.emit("a", 1);
b.emit("b", 1);

const xs: (string | number | undefined)[] = ["a", 2, undefined];
for (let i = 0; i < xs.length; i++) {
  if (typeof xs[i] === "string") console.log(xs[i].length);
  else if (xs[i] !== undefined) console.log(xs[i] + 1);
}

// Then something else may be there.
let i = 0;
if (typeof xs[i] === "string") {
  i++;
  console.log(typeof xs[i]);
}
const at = 0, other = 0;
if (typeof xs[at] === "string") {
  xs[other] = 5;
  console.log(typeof xs[at]);
}
xs[0] = "s";
const change = () => {
  xs[0] = 9;
};
if (typeof xs[at] === "string") {
  change();
  console.log(typeof xs[at]);
}
xs[0] = "s";
if (typeof xs[at] === "string") {
  for (let n = 0; n < 2; n++) {
    console.log(typeof xs[at]);
    xs[0] = n;
  }
}
const o: Record<string, number | string | undefined> = {};
const k = "a" as string;
o[k] = 5;
const v = o[k];
o[k] = "s";
console.log(v, o[k]);
delete o[k];
console.log(o[k]);
export {};
