// Programs that ask whether a class of `Intl` is there.
const has = typeof Intl !== "undefined" && !!Intl.RelativeTimeFormat;
console.log(has, typeof Intl !== "undefined" && !!Intl.Nope, typeof Intl.DateTimeFormat, typeof Intl.Nope);
console.log(!!Intl.Locale && ("weekInfo" in Intl.Locale.prototype || "getWeekInfo" in Intl.Locale.prototype));
if (Intl.ListFormat) console.log(new Intl.ListFormat("en").format(["a", "b"]));
if (!Intl.Nope) console.log("no Nope", Intl.Nope ? 1 : 2);
const w = new Intl.Locale("en-US").getWeekInfo();
console.log(w.firstDay, { minimalDays: 4, ...w });

class Day {
  constructor(n) { this.n = n; }
  toLocaleString(options = { long: false }) { return (options.long ? "day " : "d") + this.n; }
}
const d = new Day(3);
console.log(d.toLocaleString(), d.toLocaleString({ long: true }), (1234.5).toLocaleString("en-US"));
console.log(Array.prototype.concat(...[[1], [2, 3]]), Array.prototype.concat([1], 2, [3]).length);
const show = (o) => JSON.stringify(o), put = (o) => console.log(show({ s: 1, ...o }));
put({ a: 1 }); put({ b: "x" }); put({ a: 2, b: "y", c: [1] });
