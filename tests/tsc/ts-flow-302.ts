// Object literals that only the strings in them tell apart.
type Act = { t: "start" } | { t: "end"; code: number };
type Shape = { k: "a"; n: number } | { k: "b"; s: string };
type State = "idle" | "run" | "done";

const next: Record<State, Partial<Record<Act["t"], State>>> = {
  idle: { start: "run" },
  run: { end: "done" },
  done: {},
};
const step = (s: State, a: Act): State => next[s][a.t] ?? s;
const acts = (["start", "end"] as const).map((t) => (t === "end" ? { t, code: 7 } : { t }));
console.log(acts.reduce<State>(step, "idle"));

const codeOf = (a: Act) => (a.t === "end" ? a.code + 1 : -1);
console.log(acts.map(codeOf), acts.map((a) => codeOf(a)));

const area = (x: Shape) => {
  switch (x.k) {
    case "a":
      return x.n + 0.5;
    case "b":
      return x.s.length;
  }
};
const make = (k: "a" | "b") => (k === "a" ? { k, n: 4 } : { k, s: "xyz" });
console.log(area(make("a")), area(make("b")), make("a"), JSON.stringify(make("b")));

const shapes: Shape[] = (["a", "b"] as const).map(make);
for (const x of shapes) {
  if (x.k === "a") console.log(x.n * 2);
  else console.log(x.s.toUpperCase());
}

console.log(((x: number, { y } = { y: 2 }) => x + y)(1));
