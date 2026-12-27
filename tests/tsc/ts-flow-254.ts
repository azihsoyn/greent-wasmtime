// Invoices: money in cents, dates, a table with aligned columns, validation with paths, and a diff of two versions.
type Cents = number & { readonly __cents: true };
const cents = (n: number) => Math.round(n * 100) as Cents;
const money = (c: Cents, currency = "USD") => new Intl.NumberFormat("en-US", { style: "currency", currency }).format(c / 100);
interface Line { sku: string; qty: number; price: Cents; discount?: { kind: "percent"; value: number } | { kind: "fixed"; value: Cents } }
interface Invoice { id: string; issued: Date; customer: { name: string; address?: { city: string; zip: string } }; lines: Line[]; paid: boolean }
const lineTotal = ({ qty, price, discount }: Line): Cents => { const all = qty * price; switch (discount?.kind) { case "percent": return Math.round(all * (1 - discount.value / 100)) as Cents; case "fixed": return Math.max(0, all - discount.value) as Cents; case undefined: return all as Cents; } };
const total = (inv: Invoice) => inv.lines.map(lineTotal).reduce((a, b) => (a + b) as Cents, 0 as Cents);
function table<T extends object, K extends keyof T & string>(rows: T[], cols: { key: K; title?: string; align?: "left" | "right"; show?: (v: T[K], row: T) => string }[]): string {
  const cells = rows.map(r => cols.map(c => (c.show ? c.show(r[c.key], r) : String(r[c.key])))), heads = cols.map(c => c.title ?? c.key[0]!.toUpperCase() + c.key.slice(1));
  const widths = heads.map((h, i) => Math.max(h.length, ...cells.map(r => r[i]!.length)));
  const line = (xs: string[]) => "| " + xs.map((x, i) => (cols[i]!.align === "right" ? x.padStart(widths[i]!) : x.padEnd(widths[i]!))).join(" | ") + " |";
  return [line(heads), "|" + widths.map((w, i) => (cols[i]!.align === "right" ? "-".repeat(w + 1) + ":" : "-".repeat(w + 2))).join("|") + "|", ...cells.map(line)].join("\n");
}
type Issue = { path: (string | number)[]; message: string };
function validate(x: unknown): { ok: true; value: Invoice } | { ok: false; issues: Issue[] } {
  const issues: Issue[] = [], bad = (path: (string | number)[], message: string) => void issues.push({ path, message });
  const isObj = (v: unknown): v is Record<string, unknown> => typeof v === "object" && v !== null && !Array.isArray(v);
  if (!isObj(x)) return { ok: false, issues: [{ path: [], message: "expected an object" }] };
  if (typeof x.id !== "string" || !/^INV-\d+$/.test(x.id)) bad(["id"], "expected INV-<number>");
  const issued = new Date(String(x.issued)); if (Number.isNaN(issued.getTime())) bad(["issued"], "expected a date");
  if (!isObj(x.customer) || typeof x.customer.name !== "string") bad(["customer", "name"], "required");
  if (!Array.isArray(x.lines) || !x.lines.length) bad(["lines"], "expected at least one line");
  else x.lines.forEach((l: unknown, i) => { if (!isObj(l)) return bad(["lines", i], "expected an object"); for (const k of ["qty", "price"] as const) if (typeof l[k] !== "number" || (l[k] as number) < 0) bad(["lines", i, k], `expected a positive number, got ${JSON.stringify(l[k])}`); });
  return issues.length ? { ok: false, issues } : { ok: true, value: { ...(x as unknown as Invoice), issued } };
}
const good = validate(JSON.parse(`{"id":"INV-7","issued":"2026-02-28T12:00:00Z","customer":{"name":"Zoë","address":{"city":"Kyoto","zip":"600"}},"paid":false,"lines":[{"sku":"A-1","qty":3,"price":1999},{"sku":"B-22","qty":10,"price":50,"discount":{"kind":"percent","value":15}},{"sku":"C","qty":1,"price":12345678,"discount":{"kind":"fixed","value":678}}]}`));
if (good.ok) {
  const inv = good.value; console.log(table(inv.lines, [{ key: "sku", title: "SKU" }, { key: "qty", align: "right" }, { key: "price", align: "right", show: (v, l) => (typeof v === "number" ? money(v as Cents) : "?") + (l.discount ? "*" : "") }]));
  const due = new Date(inv.issued); due.setUTCMonth(due.getUTCMonth() + 1); due.setUTCDate(0); console.log(money(total(inv)), money(total(inv), "EUR"), due.toISOString().slice(0, 10), inv.customer.address?.city ?? "-");
}
const bad = validate({ id: "7", issued: "soon", customer: {}, lines: [{ qty: -1, price: 1 }, 5, { qty: 2, price: "x" }] }); if (!bad.ok) for (const { path, message } of bad.issues) console.log(path.reduce<string>((s, p) => (typeof p === "number" ? `${s}[${p}]` : s ? `${s}.${p}` : p), ""), "-", message);
type Diff = { op: "add" | "remove" | "change"; path: string; from?: unknown; to?: unknown };
function* diff(a: unknown, b: unknown, path = ""): Generator<Diff> { if (Object.is(a, b)) return; if (typeof a === "object" && typeof b === "object" && a && b) { const x = a as Record<string, unknown>, y = b as Record<string, unknown>; for (const k of new Set([...Object.keys(x), ...Object.keys(y)])) { const p = `${path}/${k}`; if (!(k in y)) yield { op: "remove", path: p, from: x[k] }; else if (!(k in x)) yield { op: "add", path: p, to: y[k] }; else yield* diff(x[k], y[k], p); } } else yield { op: "change", path, from: a, to: b }; }
console.log([...diff({ a: 1, b: [1, 2], c: { d: "x" } }, { a: 2, b: [1, 3, 4], c: {}, e: null })]);
console.log(cents(19.99), money(cents(-1234.5)), validate(null));
export {};
