// Parameters that only a default value types, where a function type is expected.
{ const c = { Cookie: "x" }; type I = { body?: unknown; headers?: Record<string, string> }; for (const [m, u, i] of [["P", "/a", { body: { t: "a" } }], ["P", "/b", { body: { t: "f", g: ["x"] }, headers: c }], ["G", "/c"]] as ["P" | "G", string, I?][]) console.log(m, u, i); }
{ type I = { body?: unknown }; const xs = [["P", { body: { t: "a" } }], ["P", { body: { t: "f", g: ["x"] } }]] as [string, I?][]; console.log(xs); }
{ const c = { Cookie: "x" }; type I = { headers?: Record<string, string> }; const xs = [["P", { headers: c }], ["G"]] as [string, I?][]; console.log(xs.length, xs[0]); }
{ const c = { Cookie: "x" }; type I = { body?: unknown; headers?: Record<string, string> }; const xs: [string, I?][] = [["P", { headers: c, body: 1 }], ["G"]]; console.log(xs.length, xs[0]); }
{ type V = number | string; const F: { [n: string]: (...a: (V | V[])[]) => V } = { IF: (c, a, b = 0) => (c ? a : b) as V, LEN: (s) => String(s).length }; console.log(F.IF(1, "x"), F.IF(0, "x"), F.IF(0, 1, "z"), F["LEN"]("abc")); }
{ type F = (a: string | number, b?: string | number) => string; const f: F = (a, b = 0) => a + "/" + b; console.log(f(1), f("a", "b")); const g: (x?: string[] | string) => number = (x = "abc") => x.length; console.log(g(), g(["q"])); }
