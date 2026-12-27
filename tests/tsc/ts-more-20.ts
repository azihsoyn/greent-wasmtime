// CSV, dates, grouping and a report.
const csv = `date,who,amount\n2024-01-05,ann,10.5\n2024-01-20,bob,3\n2024-02-02,ann,"1,200"\n2024-02-10,cy,`;
function parseLine(l: string): string[] { const out: string[] = []; let cur = "", q = false; for (const c of l) { if (c === '"') q = !q; else if (c === "," && !q) { out.push(cur); cur = ""; } else cur += c; } return out.concat(cur); }
const [head, ...lines] = csv.split("\n"); const cols = parseLine(head) as ["date", "who", "amount"]; type Row = Record<(typeof cols)[number], string>;
const rows = lines.map((l) => { const v = parseLine(l); return Object.fromEntries(cols.map((c, i) => [c, v[i]])) as Row; }); console.log(rows[2]);
const recs = rows.map(({ date, who, amount }) => ({ date: new Date(date), who, amount: Number(amount.replaceAll(",", "")) || 0 })); const by = new Map<string, { total: number; days: number[] }>();
for (const { date, amount } of recs) { const k = date.toISOString().slice(0, 7); const g = by.get(k) ?? { total: 0, days: [] }; g.total += amount; g.days.push(date.getUTCDate()); by.set(k, g); }
console.log(by); const f = new Intl.NumberFormat("en-US", { style: "currency", currency: "USD" }); for (const [k, { total }] of [...by].sort((a, b) => b[1].total - a[1].total)) console.log(k.padEnd(10, "."), f.format(total).padStart(10));
console.table(recs.map(({ who, amount }) => ({ who, amount }))); console.log(Object.entries(Object.groupBy(recs, (r) => r.who)).map(([k, v]) => [k, v?.length ?? 0] as const));
