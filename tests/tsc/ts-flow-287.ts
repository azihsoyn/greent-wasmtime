// Function values that change what they are given, in the ways that they can be reached.
type F1 = (r: Record<string, unknown>) => void; const set1 = (r: any) => { r.n = 5; }; const u1: unknown[] = [set1]; const f1 = u1[0] as F1; const p1 = { n: 1 }; f1(p1); console.log(p1.n);
type F2 = (r: Record<string, unknown>) => void; const set2 = (r: Record<string, unknown>) => { r.n = 5; }; const u2: unknown[] = [set2]; const f2 = u2[0] as F2; const p2 = { n: 1 }; f2(p2); console.log(p2.n);
type F3 = (r: Record<string, unknown>) => void; const set3: F3 = r => { r["n"] = 5; }; const fs3 = new Map<string, unknown>([["a", set3]]); const f3 = fs3.get("a"); const p3 = { n: 1 }; if (typeof f3 === "function") (f3 as F3)(p3); console.log(p3.n);
class C4 { n = 0; set(r: Record<string, unknown>) { r["n"] = 5; } } type F4 = (r: Record<string, unknown>) => void; const c4 = new C4(); const f4: F4 = c4.set.bind(c4); const fs4: F4[] = [f4]; const p4 = { n: 1 }; fs4[0]!(p4); console.log(p4.n);
class C5 { set(r: Record<string, unknown>) { r["n"] = 5; } } type S5 = { set: (r: Record<string, unknown>) => void }; const s5: S5 = new C5(); const p5 = { n: 1 }; s5.set(p5); console.log(p5.n);
type F6 = (r: Record<string, unknown>) => void; const o6 = { set(r: Record<string, unknown>) { r["n"] = 5; } }; const fs6: F6[] = [o6.set]; const p6 = { n: 1 }; fs6[0]!(p6); console.log(p6.n);
type F7 = (r: Record<string, unknown>) => Promise<void>; const fs7: F7[] = [async r => { await null; r["n"] = 5; }]; const p7 = { n: 1 }; await fs7[0]!(p7); console.log(p7.n);
type F8 = (r?: Record<string, unknown>) => void; const fs8: F8[] = [(r = {}) => { r["n"] = 5; }]; const p8 = { n: 1 }; fs8[0]!(p8); console.log(p8.n);
export {};
