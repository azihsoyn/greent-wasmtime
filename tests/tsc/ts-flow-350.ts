// Dictionaries given to functions that only ask what they are, and literals
// returned from a `switch`, an `if` or a `try` where a type is expected.
{ const a = (v: Record<string, any>, l: string) => { if (v === null || typeof v !== "object") throw new TypeError(l); }; const f = (r: Record<string, string> = {}) => { a(r, "x"); return Object.keys(r).length; }; console.log(f({ q: "1" }), f()); }
{ const a = (v: Record<string, any>, l: string) => { if (Array.isArray(v)) throw new TypeError(l); }; const f = (r: Record<string, string> = {}) => { a(r, "x"); return Object.keys(r).length; }; console.log(f({ q: "1" }), f()); }
{ const a = (v: Record<string, any>, l: string) => { if (Object.prototype.toString.call(v) !== "[object Object]") throw new TypeError(l); }; const f = (r: Record<string, string> = {}) => { a(r, "x"); return Object.keys(r).length; }; console.log(f({ q: "1" }), f()); }
{ const a = (v: Record<string, any>, l: string) => { if (v === null) throw new TypeError(l + typeof v); }; const f = (r: Record<string, string> = {}) => { a(r, "x"); return Object.keys(r).length; }; console.log(f({ q: "1" }), f()); }
{ type Me = "GET" | "POST"; interface Req { id: number; m: Me; b?: string } const r: Req[] = Array.from({ length: 5 }, (_, i) => { switch (i % 3) { case 0: return { id: i, m: "POST", b: "x" }; case 1: return { id: i, m: "GET" }; default: return { id: i, m: "GET" }; } }); console.log(r); }
{ type Me = "GET" | "POST"; interface Req { id: number; m: Me; b?: string } const r: Req[] = Array.from({ length: 5 }, (_, i) => { if (i > 2) return { id: i, m: "POST", b: "x" }; return { id: i, m: "GET" }; }); console.log(r); }
{ type Me = "GET" | "POST"; interface Req { id: number; m: Me } const r: Req[] = Array.from({ length: 5 }, (_, i) => { return { id: i, m: "GET" }; }); console.log(r); }
{ type Me = "GET" | "POST"; interface Req { id: number; m: Me; b?: string } const r: Req[] = [1, 2, 3].map((i) => { if (i > 1) { return { id: i, m: "POST", b: "x" }; } else { return { id: i, m: "GET" }; } }); console.log(r); const t: Req[] = [1, 2].map((i) => { try { return { id: i, m: "GET" }; } catch { return { id: 0, m: "POST", b: "e" }; } }); console.log(t); }
export {};
