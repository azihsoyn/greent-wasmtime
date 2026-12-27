// Tables, maps and lists that are asked for an element past the end of an array.
class P1 { #t = ["a"]; #i = 0; #peek() { return this.#t[this.#i]; } f() { const ops: readonly string[] = ["a", "b"]; let n = 0; while (ops.includes(this.#peek())) { this.#i++; n++; } return n; } } console.log(new P1().f());
class P2 { #t = ["a"]; #i = 0; #peek() { return this.#t[this.#i]; } f() { return this.#peek() === undefined; } g() { const ops = ["a", "b"]; this.#i = 1; return [ops.includes(this.#peek()), ops.indexOf(this.#peek())]; } } console.log(new P2().f(), new P2().g());
{ const t = ["a"]; const ops = ["a", "b"]; let i = 0; while (ops.includes(t[i])) i++; console.log(i); }
{ const t = [1, 2]; const ops = [1, 2, 3]; let i = 0; while (ops.indexOf(t[i]) >= 0) i++; console.log(i, ops.lastIndexOf(t[9])); }
{ const t = ["a", "b"]; const ops = new Set(["a", "b"]); let i = 0; while (ops.has(t[i])) i++; console.log(i); }
{ const t = ["a", "b"]; const m = new Map([["a", 1], ["b", 2]]); let i = 0, s = 0; while (m.has(t[i])) { s += m.get(t[i])!; i++; } console.log(i, s, m.get(t[i])); }
{ const t = ["a", "b"]; const m: Record<string, number> = { a: 1, b: 2 }; let i = 0; while (t[i] in m) i++; console.log(i, m[t[i]]); }
{ const f = async () => 1; const g = async () => { const i = 2; return [i, (await f()) - 3] as const; }; console.log(await g()); }
{ const f = async () => 1; console.log(await Promise.all([1, 2].map(async (i) => [i, (await f()) - i] as const))); }
{ const f = async () => 1; const g = async (k: string) => ({ kind: "ok", k, v: await f() }) as const; const r = await g("q"); console.log(r, r.kind === "ok"); }
{ const t = ["+"]; const P: Record<string, number> = { "+": 1 }; const p = P[t[3]]; console.log(p === undefined, P[t[3]] ?? 0, P[t[0]]); }
{ const t = ["+"]; const P: Record<string, number> = { "+": 1 }; let i = 0; while (P[t[i]] > 0) i++; console.log(i); }
{ const t = ["+"]; const P = { "+": 1, "-": 1 } as const; let i = 0; while (t[i] in P) i++; console.log(i); }
{ const t = ["+"]; const P: Partial<Record<string, number>> = { "+": 1 }; let i = 0, p; while ((p = P[t[i]]) !== undefined && p > 0) i++; console.log(i); }
{ const t = [{ v: "+" }]; const P: Record<string, number> = { "+": 1 }; let i = 0; while (t[i]?.v in P) i++; console.log(i, P[t[i]?.v]); }
class P16 { #t = "1 + 2 * 3 - 4".split(" "); #i = 0; static bind: Record<string, number> = { "+": 1, "-": 1, "*": 2 }; #peek() { return this.#t[this.#i]; } parse(min = 0): string { let left = this.#t[this.#i++]; while (P16.bind[this.#peek()] > min) { const op = this.#t[this.#i++]; left = `(${left} ${op} ${this.parse(P16.bind[op])})`; } return left; } } console.log(new P16().parse());
class P17 { #t = "1 + 2 * 3 - 4".split(" "); #i = 0; static bind = new Map([["+", 1], ["-", 1], ["*", 2]]); #peek() { return this.#t[this.#i]; } parse(min = 0): string { let left = this.#t[this.#i++]; while ((P17.bind.get(this.#peek()) ?? 0) > min) { const op = this.#t[this.#i++]; left = `(${left} ${op} ${this.parse(P17.bind.get(op)!)})`; } return left; } } console.log(new P17().parse());
class P18 { static s = new Set(["+"]); static xs = [1, 2]; static m = new Map([["a", 1]]); static f() { return P18.m.get("a"); } } console.log(P18.s.has("+"), P18.xs, P18.f());
{ const r: Record<string, number> = { a: 1 }; console.log(r["b"] > 0, r["b"] <= 0, 1 < r["b"], 0 < r["a"], ["a", "b", "c"].filter((k) => r[k] >= 1), r.a > 0); }
{ const ks = ["a", "b"]; const m = new Map([["a", 1]]); const out: unknown[] = []; for (let i = 0; i < ks.length; i++) { out.push(m.get(ks[i])); i++; out.push(m.get(ks[i])); i++; out.push(m.get(ks[i])); } console.log(out); }
{ let ks = ["a", "b"]; const m = new Map([["a", 1]]); const out: unknown[] = []; for (let i = 0; i < ks.length; i++) { out.push(m.get(ks[i])); ks = []; out.push(m.get(ks[i]), m.has(ks[i])); } console.log(out); }
{ const t: Record<string, number> = { a: 1 }; const ks = ["a", "b"]; let n = 0; for (let i = 0; i < ks.length; i++) { if (ks[i] in t) n += t[ks[i]]; } console.log(n); }
