// Units, dates and money: tagged types, tables, formatting and a report made in parts.
import { go } from "greent:threads";
declare const tag: unique symbol; type Tagged<T, K extends string> = T & { readonly [tag]?: K }; type Cents = Tagged<number, "cents">; type Iso = `${number}-${number}-${number}`;
const Kind = { Food: "food", Rent: "rent", Fun: "fun" } as const; type Kind = (typeof Kind)[keyof typeof Kind];
interface Tx { readonly date: Iso; readonly kind: Kind; readonly amount: Cents; note?: string } const cents = (n: number): Cents => Math.round(n * 100) as Cents;
const txs: readonly Tx[] = Array.from({ length: 90 }, (_, i): Tx => { const d = new Date(Date.UTC(2026, 0, 1 + i)); return { date: d.toISOString().slice(0, 10) as Iso, kind: Object.values(Kind)[i % 3], amount: cents(((i * 37) % 100) / 3), ...(i % 10 === 0 && { note: `n${i}` }) }; });
const money = new Intl.NumberFormat("en-US", { style: "currency", currency: "USD" }); const fmt = (c: Cents) => money.format(c / 100);
type Totals = { [K in Kind]: Cents } & { all: Cents }; const empty = (): Totals => ({ food: 0, rent: 0, fun: 0, all: 0 });
const byMonth = Object.groupBy(txs, (t) => t.date.slice(0, 7)); const totals = await Promise.all(Object.entries(byMonth).map(([month, list]) => go((): [string, Totals, string[]] => { const t = empty(); for (const { kind, amount } of list ?? []) { t[kind] += amount; t.all += amount; } return [month, t, (list ?? []).flatMap((x) => x.note ?? [])]; })));
for (const [month, { all, ...rest }, notes] of totals) { const name = new Date(`${month}-01T00:00:00Z`).toLocaleDateString("en-US", { month: "long", year: "numeric", timeZone: "UTC" }); console.log(name.padEnd(16), fmt(all).padStart(10), Object.entries(rest).map(([k, v]) => `${k}=${fmt(v)}`).join(" "), notes); }
const best = txs.reduce((a, b) => (b.amount > a.amount ? b : a)); console.log(best, txs.filter((t): t is Tx & { note: string } => t.note !== undefined).map((t) => t.note.toUpperCase()).join());
const days = (a: Iso, b: Iso) => (Date.parse(b) - Date.parse(a)) / 864e5; console.log(days("2026-01-01", "2026-03-31"), days(txs[0].date, txs.at(-1)!.date));
