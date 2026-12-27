const o = Object.fromEntries([[2, "b"], [1, "a"]] as [number, string][]); console.log(o, o[1]); console.log(Object.fromEntries(new Map([[3, true]])));
type P = { a: number; b?: string }; const cache: Record<string, unknown>[] = [];
function f(n: number): P { const out: Record<string, unknown> = {}; out.a = n; if (n > 1) out["b"] = "x"; return out as P; } console.log(f(1), f(2), "b" in f(1));
const g = (n: number): P => { const r: any = {}; r.a = n; return r as P; }; console.log(g(3));
