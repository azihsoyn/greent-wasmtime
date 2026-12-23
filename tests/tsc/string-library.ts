// String methods that are written in TypeScript, and errors.
const s = "Hello, World";
console.log(s.padStart(15, "ab"), s.padEnd(15) + "|", s.padStart(3), "5".padStart(3, "0"), "x".padEnd(4, ""));
console.log(s.at(0), s.at(-1), s.at(99) ?? "none", s[4], s.substr(-5, 3), s.substr(7));
console.log(s.replace("l", "L"), s.replaceAll("l", "L"), s.replace("zz", "y"), "abc".replaceAll("", "-"), "aaa".replaceAll("aa", "b"));
console.log("a.b.c".replace(".", "[$&$$$`$']"), "a.b.c".replaceAll(".", "<$&>"), "x1y1".replaceAll("1", (m, at) => m + at));
console.log(s.toUpperCase(), s.toLowerCase(), "straße ÀÉ ñ ŉ".toUpperCase(), "ÀÉÑ ΑΣ ΣΑ ДЖ İ".toLowerCase(), "𐐨𐐀".toUpperCase() === "𐐀𐐀");
console.log("a😀b".codePointAt(1), "a😀b".codePointAt(2), "a".codePointAt(5) ?? "none", String.fromCodePoint(97, 128512, 98));
const words = ["banana", "Apple", "cherry", "apple", "Banana", "a b", "a-b", "a1", "A2"];
console.log(words.sort((a, b) => a.localeCompare(b)).join(), "a".localeCompare("b"), "b".localeCompare("a"), "a".localeCompare("a"));
for (const [i, w] of ["x", "y"].entries()) console.log(i, w);
for (const i of ["x", "y"].keys()) console.log(i);
for (const w of ["x", "y"].values()) console.log(w);

class Named { n = 3; toString(): string { return "Named " + this.n; } }
console.log(String(new Named()), `${new Named()}`, "is " + new Named());
class HttpError extends Error {
  status: number;
  constructor(status: number, message: string) { super(message); this.name = "HttpError"; this.status = status; }
}
const errors: Error[] = [new Error(), new Error("m"), new TypeError("t"), new RangeError("r"), new SyntaxError("s"), new HttpError(404, "not found")];
for (const e of errors) console.log(e.name, e.message, String(e), e instanceof TypeError, e instanceof HttpError ? e.status : 0);
