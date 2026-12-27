// Reads past the end of an array in `typeof` tests and `?:`.
const tag = (s: TemplateStringsArray, ...v: (string | number | (() => string))[]) =>
  s.raw.map((x, i) => x + (typeof v[i] === "function" ? (v[i] as () => string)() : v[i] ?? "")).join("");
console.log(tag`a${1}b${() => "f"}c${"z"}\n`);

const v: (number | (() => string))[] = [1, () => "called"];
const at = (i: number) => (typeof v[i] === "function" ? (v[i] as () => string)() : v[i]) ?? "none";
console.log(at(0), at(1), at(2));
if (typeof v[3] === "number") console.log("number");
else console.log(v[3]);
console.log(typeof v[2] !== "undefined", typeof v[2] === "undefined", typeof v[9] === "object");
const names = ["a", "b"];
const pick = (first: boolean, i: number) => (first ? names[0] : names[i]) ?? "nobody";
console.log(pick(true, 5), pick(false, 1), pick(false, 5));
const nums = [0, 1];
console.log((nums.length > 1 ? nums[7] : 3) ?? -1, (nums.length > 1 ? nums[0] : 3) ?? -1);
