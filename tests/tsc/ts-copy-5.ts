interface Base { id: number } interface Named extends Base { name: string;  } interface Aged extends Base { age: number }
const xs: Base[] = [{ id: 1, name: "n" } as Named, { id: 2, age: 3 } as Aged, { id: 3 }];
const ys = xs.map((x) => ({ ...x, id: x.id * 10, f: (n: number) => n + x.id })); console.log(ys.map((y) => [y.id, y.f(1), Object.keys(y)]));
 let i = 0; const next = (): Base => { i++; return xs[0]; }; console.log(Object.keys({ ...next(), ...next() }), i);
const m = (a: Base, b: Base) => ({ z: 0, ...a, ...b }); console.log(m(xs[0], xs[1]).id, Object.keys(m(xs[1], xs[2])), m(xs[2], xs[1])); function up<T extends Base>(x: T, p: Partial<T>): T { return { ...x, ...p }; } console.log(up(xs[1], { id: 9 }), up(two(), { b: "q" })); function two() { return { id: 7, b: "x" }; }
