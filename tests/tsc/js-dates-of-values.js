// `Date` with arguments whose type is only known when the program runs.
const parts = "2024-03-05T06:07:08".match(/(\d+)-(\d+)-(\d+)T(\d+):(\d+):(\d+)/);
console.log(new Date(Date.UTC(parts[1], parts[2] - 1, parts[3], parts[4], parts[5], parts[6])).toISOString());
const make = (x) => new Date(x).getTime();
console.log(make(5), make("2024-03-05T06:07:08Z"), make(new Date(7)), make(null), make("nope"), make(undefined));
const y = "2020";
console.log(new Date(Date.UTC(y, "1")).toISOString());
