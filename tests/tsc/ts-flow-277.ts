// Records as objects whose fields may be missing, and pick and omit.
function om1<T extends object, K extends keyof T>(o: T, k1: K): Pick<T, K> { const out1 = {} as Record<string, unknown>; out1[k1 as string] = o[k1]; return out1 as Pick<T, K>; } console.log(om1({ a: 1, b: "x", c: true }, "b"));
function om2<T extends object, K extends keyof T>(o: T, ...ks: K[]): Pick<T, K> { const out2 = {} as Pick<T, K>; for (const k2 of ks) out2[k2] = o[k2]; return out2; } console.log(om2({ a: 1, b: "x", c: true }, "b", "a"));
function om3<T extends object, K extends keyof T>(o: T, ks3: readonly K[]): Omit<T, K> { const out3 = { ...o }; for (const k3 of ks3) delete out3[k3]; return out3; } console.log(om3({ a: 1, b: "x", c: true }, ["b"]));
function om4<T extends object, K extends keyof T>(o: T, ks: readonly K[]): Pick<T, K> { return Object.fromEntries(ks.map(k => [k, o[k]])) as Pick<T, K>; } console.log(om4({ a: 1, b: "x", c: true }, ["b", "c"]));
function om5<T extends object, K extends keyof T>(o: T, ks: K[]): Omit<T, K> { return Object.fromEntries(Object.entries(o).filter(([k]) => !ks.includes(k as K))) as Omit<T, K>; } console.log(om5({ a: 1, b: "x", c: true }, ["b"]));
const r6: Record<string, unknown> = { a: 1 }; const z6 = r6 as { a?: number }; console.log(z6.a, z6);
const r7: Record<string, number> = { a: 1 }; const z7: { a?: number; b?: number } = r7; console.log(z7.a, z7.b);
const r8: Record<string, number> = { a: 1 }; const z8 = r8 as { a?: number; b?: number }; console.log(z8.a, z8.b);
const f9 = (o: { limit?: number }) => o.limit ?? 10; const q9: Record<string, number> = { limit: 5 }; console.log(f9(q9), f9({}));
const f10 = (o: { limit?: number }) => o.limit ?? 10; const q10: Record<string, any> = { limit: 5 }; console.log(f10(q10));
const r11 = { a: 1 } as Record<string, unknown>; const z11 = r11 as Partial<{ a: number; b: string }>; z11.b = "x"; console.log(z11.a, z11.b);
export {};
