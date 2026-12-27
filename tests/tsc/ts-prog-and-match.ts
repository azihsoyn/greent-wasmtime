const f = (ok: boolean, s: string) => { const m = ok && /a(.)/.exec(s); if (!m) return "none"; return m[1]; }; console.log(f(true, "ab"), f(false, "ab"), f(true, "x"));
