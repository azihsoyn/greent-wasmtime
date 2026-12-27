// Assignments that give a value which is there.
{ interface N { next: { [c: string]: N | undefined }; end: boolean } let n: N = { next: {}, end: false }; const r = n; for (const c of "ab") n = n.next[c] ??= { next: {}, end: false }; n.end = true; console.log(r); }
{ const m: Record<string, number[] | undefined> = {}; (m["a"] ??= []).push(1); (m["a"] ??= []).push(2); console.log(m); }
{ type T = { a?: { x: number }; b?: string; n: number | null }; const t: T = { n: null }; const a = t.a ??= { x: 1 }; a.x++; const b = (t.b ??= "q").length; const n = (t.n ??= 4) + 1; console.log(t, b, n); }
{ let s: string | undefined; const len = (s ??= "abc").length; let z: number | undefined; const w = (z ||= 3) + 1; console.log(len, w, s, z); }
{ interface N { next: { [c: string]: N | undefined }; end: boolean } const root: N = { next: { a: { next: {}, end: true } }, end: false }; const at = (p: string) => { let n: N | undefined = root; for (const c of p) if (!(n = n.next[c])) return; return n; }; console.log(at("a")?.end, at("b")?.end, at("ab") === undefined); }
{ const m: Record<string, string | null> = {}; const a = (m.x = "q").length; const b = (m.x ||= "r") + "!"; const f = (): string | null => null; const c = m.y = f(); console.log(a, b, c, m); }
{ const m: Record<string, number | undefined> = {}; const a = (m.x ??= 1) + 1; const b = (m["x"] = 4) * 2; console.log(a, b, m); }
