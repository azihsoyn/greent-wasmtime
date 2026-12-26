const m = new Map<number, string>(); const f = (id: number): string => { let n = m.get(id); if (!n) m.set(id, (n = "x" + id)); return n; }; console.log(f(1), f(1), m);
