// split, into a fixed array of strings and, below, a growable one.
function show(parts: string[]): string {
  let out = `${parts.length}:`;
  for (let i = 0; i < parts.length; i++) out = out + "[" + parts[i] + "]";
  return out;
}
const csv = "name,age,,city,";
console.log(show(csv.split(",")), show(csv.split(",", 2)), show(csv.split(",", 0)), show(csv.split(",", NaN)));
console.log(show("".split(",")), show("".split("")), show("abc".split("")), show("abc".split("", 2)), show("abc".split()));
console.log(show("a--b--c".split("--")), show("a--b--c".split("-")), show("abc".split("abc")), show("abc".split("abcd")));
console.log(show("x".repeat(30).split("xx")), show(("ab".repeat(10) + "cd".repeat(10)).split("bc")));
const words = "the quick brown fox jumps over the lazy dog".split(" ");
words.push("again");
let total = 0;
for (let i = 0; i < words.length; i++) total += words[i].length;
console.log(words.length, total, words[8], words[9]);
