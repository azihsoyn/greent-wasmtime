// A published package as it is: Moment.js, from the documentation of Wasmtime.
const moment = require("../../vendor/wasmtime-src/docs/js/moment.min.2.30.1.js");
const base = "2024-02-29T12:34:56.789Z";
const tests = {
  formats: () => ["L", "LL", "LLL", "LLLL", "LT", "LTS", "Q", "w", "W", "E", "e", "gggg", "GGGG", "DDD", "DDDo", "X", "x", "Z", "ZZ", "SSS", "[at] h A", "k", "hmm", "Hmmss", "dd", "ddd", "MMM", "N", "y"].map((f) => moment.utc(base).format(f)).join("|"),
  parse: () => [moment.utc("12/25/1995", "MM/DD/YYYY").format(), moment.utc("5 March 2020 3:04 pm", "D MMMM YYYY h:mm a").format(), moment.utc("2020-13-01", "YYYY-MM-DD", true).isValid(), moment.utc("20200102").format(), moment.utc("2020-W05-3").format(), moment.utc("2020-060").format()],
  rfc: () => moment.utc("Mon, 25 Dec 1995 13:30:00 +0430").toISOString(),
  arrays: () => [moment.utc([2020, 1, 3, 4, 5]).toISOString(), moment.utc({ year: 2021, month: 5, day: 6 }).toISOString(), moment.utc(1e12).toISOString(), moment.unix(1e9).utc().toISOString()],
  add: () => [moment.utc(base).add(1, "month").format(), moment.utc(base).add({ days: 3, hours: 2 }).format(), moment.utc(base).subtract(1, "year").format(), moment.utc(base).add(2, "weeks").add(1, "quarter").format()],
  units: () => ["year", "quarter", "month", "week", "isoWeek", "day", "hour", "minute"].map((u) => moment.utc(base).startOf(u).toISOString() + moment.utc(base).endOf(u).toISOString()).join(),
  diff: () => { const a = moment.utc(base), b = moment.utc("2021-05-06"); return ["years", "months", "weeks", "days", "hours", "seconds"].map((u) => a.diff(b, u)).concat(a.diff(b, "months", true)); },
  from: () => { const a = moment.utc(base); return [a.from(moment.utc("2024-03-01")), a.to(moment.utc("2025-03-01")), moment.utc(base).from(base), a.from(moment.utc("2024-02-29T12:00"), true)]; },
  calendar: () => { const a = moment.utc(base); return [-8, -3, -1, 0, 1, 3, 9].map((d) => a.clone().add(d, "days").calendar(a)); },
  get: () => { const a = moment.utc(base); return [a.year(), a.month(), a.date(), a.day(), a.dayOfYear(), a.week(), a.isoWeek(), a.weekday(), a.quarter(), a.daysInMonth(), a.isLeapYear(), a.get("hour"), a.weeksInYear(), a.milliseconds()]; },
  set: () => { const a = moment.utc(base); return [a.clone().year(2023).format(), a.clone().month("June").format(), a.clone().set("date", 40).format(), a.clone().day("Sunday").format(), a.clone().set({ hour: 1, minute: 2 }).format(), a.clone().dayOfYear(1).format()]; },
  compare: () => { const a = moment.utc(base), b = a.clone().add(1, "day"); return [a.isBefore(b), a.isAfter(b), a.isSame(b, "month"), a.isSame(b), a.isBetween("2024-01-01", "2025-01-01"), a.isSameOrBefore(a), moment.max(a, b).date(), moment.min(a, b).date()]; },
  duration: () => { const d = moment.duration({ hours: 25, minutes: 3 }); return [d.asMinutes(), d.humanize(), d.toISOString(), d.days(), d.hours(), moment.duration(5000).asSeconds(), moment.duration("P1Y2M3DT4H5M6S").asDays(), moment.duration("1.02:03:04").toISOString(), moment.duration(3, "months").humanize(true), d.add(1, "day").as("hours"), d.locale()]; },
  offsets: () => [moment.utc(base).utcOffset(120).format(), moment.parseZone("2013-01-01T00:00:00-13:00").format(), moment.parseZone("2013-01-01T00:00:00-13:00").utcOffset(), moment.utc(base).utcOffset("+05:30").toString()],
  locale: () => { moment.defineLocale("xx", { months: "a_b_c_d_e_f_g_h_i_j_k_l".split("_"), ordinal: (n) => n + "x", parentLocale: "en", relativeTime: { d: "ein Tag" } }); const r = [moment.utc(base).locale("xx").format("MMMM Do dddd"), moment.locales(), moment.duration(1, "day").locale("xx").humanize()]; moment.locale("en"); return r; },
  json: () => JSON.stringify({ a: moment.utc(base), d: moment.duration(90, "minutes") }),
  value: () => [moment.utc(base).valueOf(), +moment.utc(base), moment.utc(base).unix(), moment.utc(base) - moment.utc("2024-01-01"), moment.isMoment(moment()), moment.isDate(new Date()), moment.isDuration(moment.duration(1))],
  invalid: () => [moment("x", "YYYY").format(), moment.invalid().isValid(), moment.utc(NaN).toISOString(), moment.utc("2020-02-31").isValid(), moment.utc("2020-02-31").invalidAt()],
  names: () => [moment.months(), moment.weekdaysShort(), moment.monthsShort(3), moment.weekdaysMin(1)],
  object: () => [moment.utc(base).toObject(), moment.utc(base).toArray(), moment.normalizeUnits("y"), moment.version],
  inspect: () => moment.utc(base).inspect(),
};
for (const k in tests) { try { console.log(k, tests[k]()); } catch (e) { console.log(k, "THROWS", e.message); } }
