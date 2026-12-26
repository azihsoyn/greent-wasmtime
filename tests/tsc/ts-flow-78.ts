type Params<P extends string> = P extends `${string}:${infer A}/${infer R}` ? { [K in A | keyof Params<`/${R}`>]: string } : P extends `${string}:${infer A}` ? { [K in A]: string } : Record<never, string>;
const a: Params<"/a/:x/b/:y"> = { x: "1", y: "2" }; console.log(a, a.x + a.y);
const b: Params<"/a/:only/end"> = { only: "z" }; console.log(b);
type Split<S extends string, D extends string> = S extends `${infer H}${D}${infer T}` ? [H, ...Split<T, D>] : [S];
const s: Split<"a.b.c", "."> = ["a", "b", "c"]; console.log(s, s.length);
type Event<T extends string> = T extends `on${infer E}` ? Uncapitalize<E> : never; const e: Event<"onClick" | "onKeyUp" | "other"> = "keyUp"; console.log(e);
type Getters<T> = { [K in keyof T as `get${Capitalize<string & K>}`]: () => T[K] }; const g: Getters<{ name: string; age: number }> = { getName: () => "n", getAge: () => 3 }; console.log(g.getName(), g.getAge() + 1);
type Kind<S extends string> = S extends `${number}px` ? number : S extends `#${string}` ? string : boolean; const k1: Kind<"12px"> = 12, k2: Kind<"#fff"> = "white", k3: Kind<"auto"> = true; console.log(k1 + 1, k2.length, k3);
type First<S extends string> = S extends `${infer C}${string}` ? C : ""; const f: First<"hello"> = "h"; console.log(f);
type Trim<S extends string> = S extends ` ${infer R}` ? Trim<R> : S extends `${infer R} ` ? Trim<R> : S; const t: Trim<"  hi "> = "hi"; console.log({ t });
type Num<S extends string> = S extends `${infer N extends number}` ? N : never; const n: Num<"42"> = 42; console.log(n + 1);
function route<P extends string>(path: P, f: (p: Params<P>) => string) { const names = path.split("/").filter((x) => x.startsWith(":")).map((x) => x.slice(1)); return (...vs: string[]) => f(Object.fromEntries(names.map((n, i) => [n, vs[i]])) as Params<P>); }
console.log(route("/u/:id/p/:post", (p) => p.id + "-" + p.post)("7", "8"));
