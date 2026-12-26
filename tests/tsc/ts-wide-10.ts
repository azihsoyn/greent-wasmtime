type Head<T extends unknown[]> = T extends [infer H, ...any[]] ? H : never; type Tail<T extends unknown[]> = T extends [any, ...infer R] ? R : never; type Last<T extends unknown[]> = T extends [...any, infer L] ? L : never;
const h: Head<[number, string]> = 1; const t: Tail<[number, string, boolean]> = ["a", true]; const l: Last<[1, "z"]> = "z"; console.log(h + 1, t, t[0].length, l);
type Op = { op: "a"; v: number } | { op: "b" }; const f = (c: boolean, xs: Op[]): Op[] => { const out: Op[] = []; out.push(...(c ? xs : [{ op: "a" as const, v: 2 }])); return [...out, ...(c ? [{ op: "b" as const }] : xs)]; }; console.log(f(true, [{ op: "b" }]), f(false, []));
const n: number[] = []; let calls = 0; const g = () => { calls++; return true; }; n.push(...(g() ? [1, 2] : n)); console.log(n, calls);
