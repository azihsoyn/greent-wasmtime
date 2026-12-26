type Val = number | string | Val[]; class A { m(xs: Val[]) { return xs.length; } } class B extends A { m(xs: Val[]) { let n = 0; for (const x of xs) n += typeof x === "number" ? x : 0; return n; } } class C extends A { kept: Val[] = []; }
const deep: Val = [1, [2, "a"], 5]; const f = (a: A, v: Val) => Array.isArray(v) ? a.m(v) : -1; console.log(f(new A(), deep), f(new B(), deep), f(new C(), 1));
const zip = (ns: string[], xs: Val[]) => { const o: Record<string, Val> = {}; ns.forEach((n, i) => { o[n] = xs[i]; }); return o; }; if (typeof deep === "object") console.log(zip(["a", "b"], deep));
