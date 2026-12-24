// `Date`. The local time is UTC, so Node's output is made with TZ=UTC.
const d = new Date(2024, 1, 29, 13, 5, 9, 7);
console.log(d, d.getTime(), d.toISOString(), String(d), `${d}`, d.toDateString(), d.toTimeString(), d.toUTCString());
console.log(d.toLocaleDateString(), d.toLocaleTimeString(), d.toLocaleString());
console.log(d.getFullYear(), d.getMonth(), d.getDate(), d.getDay(), d.getHours(), d.getMinutes(), d.getSeconds(), d.getMilliseconds(), d.getTimezoneOffset());
const e = new Date("2024-03-01"); console.log(e > d, e < d, e.getTime() - d.getTime(), +e, Number(e), e >= new Date(e));
console.log({ when: e, all: [d] }, JSON.stringify({ when: e, bad: new Date(NaN) }), [new Date(NaN)]);
try { new Date(NaN).toISOString(); } catch (x) { console.log((x as Error).name, (x as Error).message); }
console.log(new Date(8.64e15).toISOString(), new Date(-8.64e15).toISOString(), new Date(8.64e15 + 1).getTime(), new Date(-1).toISOString(), String(new Date(-62198755200000)));
for (const s of ["2020", "2020-02", "2020-02-30", "2020-13-01", "2020-01-02T03:04", "2020-01-02T03:04:05Z", "2020-01-02T03:04:05.6789+09:00", "2020-01-02 03:04:05", "+012020-01-01T00:00:00Z", "-000001-01-01T00:00:00Z", "-000000-01-01T00:00:00Z", "2020-01-01T24:00:00Z", "2020-01-01T25:00:00Z", "Dec 25, 1995", "Mon, 25 Dec 1995 13:30:00 GMT", "Mon, 25 Dec 1995 13:30:00 GMT+0430", "25 December 1995", "12/25/1995", "12/25/95 1:30 PM", "1/2/03 12:00 AM", "2020/3/4 5:06:07", "Wed Dec 23 2026 14:00:00 GMT+0000 (Coordinated Universal Time)", "nonsense", "", "Feb 31 2020", "12:30", "2020-1-2", "2020-01-02T03:04:05+0900", "Jan 5", "Tue Mar 01 2022", "13/45/2020"])
  console.log(JSON.stringify(s), Date.parse(s));
const x = new Date(Date.UTC(2023, 0, 31)); x.setMonth(1); console.log(x.toISOString()); x.setDate(0); console.log(x.toISOString()); x.setHours(25, 61); console.log(x.toISOString());
x.setFullYear(2020, 1, 29); x.setFullYear(2021); console.log(x.toISOString(), x.setMinutes(-1), x.setSeconds(75, 5), x.setMilliseconds(1500), x.setTime(5)); x.setUTCFullYear(99); console.log(x.toISOString(), Date.UTC(99, 5), Date.UTC(2020), new Date(99, 0).getFullYear());
const bad = new Date("x"); console.log(bad.getDate(), String(bad), bad.toLocaleString(), bad.setMonth(3), bad.setFullYear(2000), bad);
let h = 0; for (let t = -8.64e15; t <= 8.64e15; t += 8.64e15 / 5003.7) { const q = new Date(t); h = (h * 31 + q.getUTCFullYear() * 7 + q.getUTCMonth() * 5 + q.getUTCDate() * 3 + q.getUTCDay() + q.getUTCHours() + q.getUTCSeconds() + q.getUTCMilliseconds()) % 1000003; if (Date.UTC(q.getUTCFullYear(), q.getUTCMonth(), q.getUTCDate(), q.getUTCHours(), q.getUTCMinutes(), q.getUTCSeconds(), q.getUTCMilliseconds()) !== q.getTime() && (q.getUTCFullYear() < 0 || q.getUTCFullYear() > 99)) console.log("round", t); } console.log(h);
const ds = [new Date(3), new Date(1), new Date(2)]; ds.sort((a, b) => a.getTime() - b.getTime()); console.log(ds.map((q) => q.getTime()), Math.abs(Date.now() - new Date().getTime()) < 1000, typeof Date.now(), d instanceof Date);
const from = new Date(2020, 0, 1), to = new Date(2020, 11, 31);
console.log((to.getTime() - from.getTime()) / 864e5, from < to, `${from.toISOString().slice(0, 10)} to ${to.toISOString().slice(0, 10)}`);
class Event2 { at: Date; until: Date | null = null; constructor(at: Date) { this.at = at; } get year(): number { return this.at.getFullYear(); } }
const ev = new Event2(from); console.log(ev.year, ev, ev.until?.getTime()); ev.until = to; console.log(ev.until.getMonth());
