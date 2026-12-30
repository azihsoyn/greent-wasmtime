{ const f = () => x; try { f(); } catch (e) { console.log((e as Error).message); } const x = 1; console.log(f()); }
{ function on(g: () => number): () => number { try { g(); } catch (e) { console.log((e as Error).message); } return () => 7; } const stop = on(() => stop()); console.log(stop()); }
{ class A { v: number; constructor() { this.v = z; } } try { new A(); } catch (e) { console.log((e as Error).message); } const z = 3; console.log(new A().v); }
{ function h(): number { return m(3); } try { h(); } catch (e) { console.log((e as Error).message); } const m = (q: number) => q + 1; console.log(h()); }
{ const isOdd = (n: number): boolean => n === 0 ? false : isEven(n - 1); const isEven = (n: number): boolean => n === 0 ? true : isOdd(n - 1); console.log(isOdd(7), isEven(4)); }
{ interface P7 { readonly x: number; tags: string[] } const p7: P7 = Object.freeze({ x: 1, tags: ["a"] }); p7.tags.push("b"); try { (p7 as { x: number }).x = 2; } catch (e) { console.log((e as Error).message); } console.log(p7, Object.isFrozen(p7)); }
{ const l7: number[] = [3, 1, 2]; Object.freeze(l7); for (const f of [() => l7.push(1), () => { l7[0] = 9; }, () => l7.sort(), () => l7.pop(), () => { l7.length = 0; }]) try { f(); console.log("ok"); } catch (e) { console.log((e as Error).message); } console.log(l7); }
{ class C7 { n = 1; set(n: number): void { this.n = n; } } const c7 = Object.freeze(new C7()), d7 = new C7(); d7.set(2); try { c7.set(2); } catch (e) { console.log((e as Error).message); } console.log(c7, d7); }
{ const r7: Record<string, number> = { a: 1 }; Object.preventExtensions(r7); r7.a = 2; try { r7.b = 1; } catch (e) { console.log((e as Error).message); } delete r7.a; console.log(r7, Object.isExtensible(r7)); }
export {};
