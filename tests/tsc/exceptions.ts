// Exceptions: throw, try, catch and finally, an Error subclass, catch
// variables narrowed with instanceof and typeof.
class ParseError extends Error {
  at: number;
  constructor(message: string, at: number) {
    super(message);
    this.at = at;
  }
}
function parseDigit(s: string, i: number): number {
  const c = s.charCodeAt(i);
  if (c < 48 || c > 57) throw new ParseError("not a digit: " + s.charAt(i), i);
  return c - 48;
}
function sum(s: string): number {
  let total = 0;
  for (let i = 0; i < s.length; i++) total += parseDigit(s, i);
  return total;
}
function trySum(s: string): string {
  try {
    return `ok ${sum(s)}`;
  } catch (e) {
    if (e instanceof ParseError) return `bad at ${e.at}: ${e.message}`;
    return "other";
  }
}
console.log(trySum("1234"), trySum("12x4"));
let log = "";
function steps(fail: boolean): void {
  try {
    log += "a";
    if (fail) throw "boom";
    log += "b";
  } catch (e) {
    if (typeof e === "string") log += "[" + e + "]";
  } finally {
    log += "f";
  }
  log += ";";
}
steps(false);
steps(true);
console.log(log);
function nested(): string {
  let out = "";
  try {
    try {
      throw new Error("inner");
    } finally {
      out += "F1 ";
    }
  } catch (e) {
    if (e instanceof Error) out += "caught " + e.message;
  }
  return out;
}
console.log(nested());
function loop(): number {
  let n = 0;
  for (let i = 0; i < 10; i++) {
    try {
      if (i % 3 === 0) throw i;
      n += i;
    } catch (e) {
      if (typeof e === "number") n += 100;
      if (i > 6) break;
    }
  }
  return n;
}
console.log(loop());
try {
  throw 42;
} catch (e) {
  if (typeof e === "number") console.log("top", e);
}
try {
  throw null;
} catch {
  console.log("no binding");
}
