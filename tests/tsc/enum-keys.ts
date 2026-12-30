// Enums as the keys of objects and types. Node cannot run enums, so the output
// is that of the program with each as a constant object.
enum Color1 { Red = "r", Blue = "b" } const m1 = { [Color1.Red]: 1, [Color1.Blue]: 2 }; console.log(m1[Color1.Red], m1.b);
enum Color2 { Red = "r", Blue = "b" } const m2: Record<Color2, number> = { [Color2.Red]: 1, [Color2.Blue]: 2 }; console.log(m2[Color2.Red], m2);
enum N3 { A, B = 5 } const m3: { [K in N3]: string } = { [N3.A]: "a", [N3.B]: "b" }; console.log(m3[N3.A], m3[N3.B], N3[5]);
enum Color4 { Red = "r", Blue = "b" } type M4 = { [K in Color4]: number }; const m4: M4 = { [Color4.Red]: 1, [Color4.Blue]: 2 }; let c4 = Color4.Blue as Color4; console.log(m4[c4]);
enum Color5 { Red = "r", Blue = "b" } type M5 = { [K in Color5]?: number }; const m5: M5 = { [Color5.Red]: 1 }; m5[Color5.Blue] = 3; console.log(m5);
enum Color6 { Red = "r", Blue = "b" } interface M6 { [Color6.Red]: number; [Color6.Blue]: string } const m6: M6 = { [Color6.Red]: 1, [Color6.Blue]: "x" }; console.log(m6);
const enum K { X = "x", Y = "y" } const h7: { [P in K]: (n: number) => number } = { [K.X]: (n) => n + 1, [K.Y]: (n) => n * 2 }; console.log(h7[K.X](1), h7[K.Y](4));
enum E8 { A = 1, B } class R8 { static names: { [K in E8]: string } = { [E8.A]: "one", [E8.B]: "two" }; of(e: E8) { return R8.names[e]; } } console.log(new R8().of(E8.B), new R8().of(1));
enum Op9 { Add = "+", Mul = "*" } const ops9 = { [Op9.Add]: (a: number, b: number) => a + b, [Op9.Mul]: (a: number, b: number) => a * b }; for (const o of [Op9.Add, Op9.Mul]) console.log(o, ops9[o](3, 4));
