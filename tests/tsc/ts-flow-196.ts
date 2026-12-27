// Errors with more fields than their class, and what a `catch` has as an object type.
{ const e = Object.assign(new Error("no"), { code: "ENOENT" }); console.log(e.code, e.message, e instanceof Error); }
{ const f = () => { throw Object.assign(new Error("no"), { code: "ENOENT", n: 1 }); }; try { f(); } catch (e) { const x = e as Error & { code?: string }; console.log(x.code, x.message); } }
{ const f = () => { throw Object.assign(new Error("no"), { code: "ENOENT" }); }; try { f(); } catch (e: any) { console.log(e.code, e.message, "code" in e); } }
{ const e: Error & { code?: string } = new Error("x"); console.log(e.code); e.code = "A"; console.log(e.code, e.message); }
{ const f = (e: unknown) => { const { message, code } = e as Error & { code?: string }; return code ? `[${code}] ${message}` : message; }; console.log(f(new Error("a"))); }
{ const e = new Error("x") as Error & { status: number }; e.status = 404; console.log(e.status, e.message); const g = (e: unknown) => (e as { status?: number }).status ?? 500; console.log(g(e), g(new Error("q"))); }
{ const e = Object.assign(new TypeError("t", { cause: 5 }), { code: 7, info: { a: [1] } }); console.log(e.name, e.cause, e.code + 1, e.info.a, e instanceof TypeError, e.constructor.name, String(e)); const g = (e: Error) => e.message; console.log(g(e)); }
{ const f = (n: NodeJS.ErrnoException) => n.code === "ENOENT" ? "gone" : n.message; try { throw Object.assign(new Error("x"), { code: "ENOENT" }); } catch (e) { console.log(f(e as NodeJS.ErrnoException)); } }
{ class A extends Error { code: string; constructor(c: string) { super("a"); this.code = c; } } try { throw new A("E"); } catch (e) { const x = e as Error & { code?: string }; console.log(x.code); } }
{ class A { code: string; constructor(c: string) { this.code = c; } } try { throw new A("E"); } catch (e) { const x = e as { code?: string }; console.log(x.code); } }
{ class A { code: string; constructor(c: string) { this.code = c; } } const f = () => { throw new A("E"); }; try { f(); } catch (e) { const x = e as { code?: string }; console.log(x.code); } }
{ class A { code: string; constructor(c: string) { this.code = c; } } try { throw new A("E"); } catch (e) { const x = e as { code: string }; console.log(x.code); } }
{ try { throw { code: 5, why: "x" }; } catch (e) { console.log((e as { code: number }).code, (e as { why?: string }).why); } }
{ try { throw new Error("m"); } catch (e) { console.log((e as { message: string }).message, (e as { code?: string }).code); } }
