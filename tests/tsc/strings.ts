// Strings: literals, concatenation (flat when short, a rope when long),
// length, charCodeAt, equality, truthiness and printing.

function repeat(s: string, n: number): string {
  let out = "";
  for (let i = 0; i < n; i++) {
    out += s;
  }
  return out;
}

const a = "hello";
const b = a + ", " + "world";
console.log(b);
console.log(b.length);
console.log(b.charCodeAt(0), b.charCodeAt(7), b.charCodeAt(100), b.charCodeAt(-1));

// A rope built by appending many times, then read.
const long = repeat("ab", 50000);
console.log(long.length);
console.log(long.charCodeAt(99999));
let sum = 0;
for (let i = 0; i < long.length; i += 1000) {
  sum += long.charCodeAt(i);
}
console.log(sum);

// The same text built two ways is equal; different texts are not.
const x = repeat("xy", 20);
const y = repeat("x", 1) + repeat("yx", 19) + "y";
console.log(x === y, x !== y, x === "xy", "" === "");

// The empty string is false, others are true.
if ("") {
  console.log("empty is true");
} else {
  console.log("empty is false");
}
if (x) {
  console.log("x is true");
}

// Non-ASCII text and a character outside the BMP.
const kana = "かな" + "🍣";
console.log(kana);
console.log(kana.length, kana.charCodeAt(2), kana.charCodeAt(3));

// Strings in arrays and fields.
class Named {
  name: string;
  constructor(name: string) {
    this.name = name;
  }
}
const names: string[] = ["a", "b"];
names.push("c");
let joined = "";
for (let i = 0; i < names.length; i++) {
  joined = joined + new Named(names[i]).name;
}
console.log(joined, names.length);

// Ropes joined to ropes: flattening walks right children that are ropes too.
const left = repeat("ab", 20000);
const right = repeat("cd", 20000);
const both = (left + right) + (right + left);
console.log(both.length, both.charCodeAt(39999), both.charCodeAt(40000), both.charCodeAt(80000), both.charCodeAt(159999));
let checksum = 0;
for (let i = 0; i < both.length; i += 997) {
  checksum += both.charCodeAt(i) * (i % 7);
}
console.log(checksum, both === (left + right) + (right + left), both === left + right + right + left + "x");

// Reading strings in loops: counted loops, reads out of bounds, and loops
// that assign the string or the counter.
function sumCodes(s: string): number {
  let t = 0;
  for (let i = 0; i < s.length; i++) {
    t += s.charCodeAt(i);
  }
  return t;
}
function pairs(s: string): number {
  let t = 0;
  for (let i = 0; i < s.length; i++) {
    const next = s.charCodeAt(i + 1);
    if (next === next) {
      t += next - s.charCodeAt(i);
    } else {
      t += 1000;
    }
    if (s.charCodeAt(-1) === s.charCodeAt(-1)) {
      t += 1;
    }
  }
  return t;
}
function grows(s: string): number {
  let t = 0;
  for (let i = 0; i < 5; i++) {
    s = s + "z";
    t += s.charCodeAt(s.length - 1) + s.charCodeAt(i);
  }
  return t;
}
function skips(s: string): number {
  let t = 0;
  for (let i = 0; i < s.length; i++) {
    if (s.charCodeAt(i) === 98) {
      i += 2;
    }
    t += s.charCodeAt(i);
  }
  return t;
}
function nested(a: string, b: string): number {
  let t = 0;
  let i = 0;
  while (i < a.length) {
    for (let j = 0; j < b.length; j++) {
      t += a.charCodeAt(i) * b.charCodeAt(j);
    }
    i++;
  }
  return t;
}
console.log(sumCodes(both), sumCodes(""), sumCodes(kana), pairs("abcab"), pairs(""));
console.log(grows("ab"), skips("abcabcab"), nested(repeat("xy", 30), "pq"), nested("", "pq"));
// The receiver is read before an index that assigns it.
function order(s: string, t: string): number {
  let sum = 0;
  for (let i = 0; i < 3; i++) {
    sum += s.charCodeAt((s = t, 0));
  }
  return sum;
}
console.log(order("a", "b"));
