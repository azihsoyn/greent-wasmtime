const opts: Intl.NumberFormatOptions = { style: "currency", currency: "USD", maximumFractionDigits: 0 };
const money: Intl.NumberFormat = new Intl.NumberFormat("en-US", opts);
const show = (xs: number[]): string => xs.map((x) => money.format(x)).join(" ");
console.log(show([1, 2500.75]));
const day = new Intl.DateTimeFormat("ja-JP", { dateStyle: "long", timeZone: "Asia/Tokyo" });
console.log(day.format(new Date(0)), (1234.567).toLocaleString("en-US", { maximumFractionDigits: 1 }));
const names: string[] = ["n10", "n9", "N1"];
console.log(names.sort((a, b) => a.localeCompare(b, "en", { numeric: true })).join());
