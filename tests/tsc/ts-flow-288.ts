// Function values that keep what they are given, behind other types of the parameter.
const p1 = { n: 1 }; let keep1: ((v: Record<string, unknown>) => void) | undefined; const q1 = new Promise<Record<string, unknown>>(ok => { keep1 = ok; }); keep1!(p1); p1.n = 2; console.log((await q1)["n"]);
type F2 = (r: Record<string, unknown>) => void; let kept2: unknown; const keep2 = (x: string | Record<string, unknown>) => { kept2 = x; }; const f2: F2 = keep2; const fs2 = [f2]; const p2 = { n: 1 }; fs2[0]!(p2); p2.n = 2; console.log(kept2);
type F3 = (r: Record<string, unknown>) => void; let kept3: object | undefined; const keep3 = (x: object) => { kept3 = x; }; const fs3: F3[] = [keep3]; const p3 = { n: 1 }; fs3[0]!(p3); p3.n = 2; console.log(kept3);
type F4 = (r: Record<string, unknown>) => void; let kept4: unknown; const keep4 = <T,>(x: T) => { kept4 = x; }; const fs4: F4[] = [keep4]; const p4 = { n: 1 }; fs4[0]!(p4); p4.n = 2; console.log(kept4);
type F5 = (r: Record<string, unknown>) => void; const m5 = new Map<string, Record<string, unknown>>(); const s5: Record<string, unknown>[] = []; const fs5: F5[] = [r => { m5.set("a", r); }, r => { s5.push(r); }]; const p5 = { n: 1 }; fs5.forEach(f => f(p5)); p5.n = 2; console.log(m5, s5);
type F6 = (r: Record<string, unknown>) => Record<string, unknown>; const fs6: F6[] = [r => r]; const p6 = { n: 1 }; const q6 = fs6[0]!(p6); q6["n"] = 2; console.log(p6);
type F7 = (r: Record<string, unknown>) => () => unknown; const fs7: F7[] = [r => () => r["n"]]; const p7 = { n: 1 }; const g7 = fs7[0]!(p7); p7.n = 2; console.log(g7());
type F8 = (r: Record<string, unknown>) => void; const w8 = new WeakSet<object>(); const fs8: F8[] = [r => { w8.add(r); }]; const p8 = { n: 1 }; fs8[0]!(p8); console.log(w8.has(p8));
type F9 = (r: Record<string, unknown>) => boolean; const p9 = { n: 1 }; const fs9: F9[] = [r => (r as unknown) === p9]; console.log(fs9[0]!(p9));
type F10 = (r: Record<string, unknown>) => void; let kept10: unknown; const mk10 = <T,>() => (x: T) => { kept10 = x; }; const fs10: F10[] = [mk10<Record<string, unknown>>()]; const p10 = { n: 1 }; fs10[0]!(p10); p10.n = 2; console.log(kept10);
export {};
