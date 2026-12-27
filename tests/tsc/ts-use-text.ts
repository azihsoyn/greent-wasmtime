// Text: word counts, wrapping, tables, roman numerals, dates, base64, templates.
const text = `the quick brown fox
jumps over the lazy dog the end`;
const freq = new Map<string, number>(); for (const [w] of text.matchAll(/\w+/g)) freq.set(w, (freq.get(w) ?? 0) + 1);
const top3 = [...freq.entries()].sort(([a, x], [b, y]) => y - x || a.localeCompare(b)).slice(0, 3); console.log(top3, Object.fromEntries(top3));
const wrap = (s: string, w: number) => s.split(/\s+/).reduce<string[]>((ls, x) => { const l = ls[ls.length - 1]; if (l !== undefined && (l + " " + x).length <= w) ls[ls.length - 1] = `${l} ${x}`; else ls.push(x); return ls; }, []); console.log(wrap(text, 12));
type Align = "left" | "right"; interface Col<R> { title: string; get: (r: R) => string | number; align?: Align }
function table<R>(rows: readonly R[], cols: Col<R>[]): string { const cells = [cols.map((c) => c.title), ...rows.map((r) => cols.map((c) => String(c.get(r))))]; const w = cols.map((_, i) => Math.max(...cells.map((r) => r[i].length))); return cells.map((r) => r.map((s, i) => cols[i].align === "right" ? s.padStart(w[i]) : s.padEnd(w[i])).join(" | ").trimEnd()).join("\n"); }
console.log(table([{ n: "apple", v: 1.5 }, { n: "fig", v: 22 }], [{ title: "name", get: (r) => r.n }, { title: "v", get: (r) => r.v.toFixed(1), align: "right" }]));
const roman = (n: number): string => ([[1000, "M"], [900, "CM"], [500, "D"], [400, "CD"], [100, "C"], [90, "XC"], [50, "L"], [40, "XL"], [10, "X"], [9, "IX"], [5, "V"], [4, "IV"], [1, "I"]] as const).reduce((s, [v, r]) => { while (n >= v) { s += r; n -= v; } return s; }, ""); console.log([4, 9, 14, 1994, 2024].map(roman));
const html = (parts: TemplateStringsArray, ...vs: unknown[]) => parts.reduce((s, p, i) => s + p + (i < vs.length ? String(vs[i]).replace(/[&<>]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;" })[c]!) : ""), ""); console.log(html`<b>${"a<b"}</b>${1 + 1}`);
console.log(btoa("hello"), atob("aGk="), encodeURIComponent("a b&c"), new TextDecoder().decode(new TextEncoder().encode("é✓")), "a,b;c".split(/[,;]/), "camelCaseWord".replace(/[A-Z]/g, (c) => "_" + c.toLowerCase()), [..."héllo"].reverse().join(""));
const camel = <S extends string>(s: S) => s.replace(/-(\w)/g, (_, c: string) => c.toUpperCase()); console.log(camel("foo-bar-baz"), "x".repeat(3), "abc".at(-1), "a-b".localeCompare("a-c"), "Ab".normalize() === "Ab", isNaN(Number("x1")), parseInt("12px"), (255).toString(16), Number("0b11"));
