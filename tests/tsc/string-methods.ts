// String methods, with JavaScript's handling of odd arguments.
const s = "Hello, world";
const rope = "ab".repeat(20) + "cd".repeat(20);
console.log(s.charAt(0), s.charAt(4.9), s.charAt(-1) === "", s.charAt(12) === "", s.charAt(NaN));
console.log(s.slice(7), s.slice(-5), s.slice(0, -7), s.slice(3, 1) === "", s.slice(), s.slice(-100, 100));
console.log(s.slice(NaN, 5), s.slice(2, Infinity), s.slice(-Infinity, 3), s.slice(5, 5) === "");
console.log(s.substring(7), s.substring(5, 0), s.substring(-3, 2), s.substring(NaN, 4), s.substring(4, 100));
console.log(s.indexOf("o"), s.indexOf("o", 5), s.indexOf("xyz"), s.indexOf(""), s.indexOf("", 100), s.indexOf("H", -5));
console.log(s.lastIndexOf("o"), s.lastIndexOf("o", 5), s.lastIndexOf("o", -1), s.lastIndexOf(""), s.lastIndexOf("l", NaN));
console.log(s.includes("world"), s.includes("World"), s.includes("o", 9), s.includes(""));
console.log(s.startsWith("Hell"), s.startsWith("ell"), s.startsWith("ell", 1), s.startsWith("", 100), s.startsWith("Hello, world!"));
console.log(s.endsWith("world"), s.endsWith("Hello", 5), s.endsWith("x"), s.endsWith("", 0), s.endsWith("H", NaN));
console.log("ab".repeat(3), "ab".repeat(0) === "", "".repeat(5) === "", "x".repeat(2.9), "q".repeat(NaN) === "");
console.log(rope.length, rope.indexOf("cd"), rope.lastIndexOf("ab"), rope.slice(38, 42), rope.includes("bc"));
const ws = " \t\n  x y　﻿\r ";
console.log("[" + ws.trim() + "]", "[" + ws.trimStart() + "]", ("[" + ws.trimEnd() + "]").length, "[" + "   ".trim() + "]");
console.log("a".concat("b", "c"), "".concat(), s.concat("!", "?"));
console.log(String.fromCharCode(72, 105), String.fromCharCode(), String.fromCharCode(65 + 65536), String.fromCharCode(-1).charCodeAt(0), String.fromCharCode(0x3042, 0x3093));
console.log("a" < "b", "b" < "a", "a" < "ab", "ab" <= "ab", "B" > "a", "abc" >= "abd", "" < "a");
console.log("かな" < "カナ", rope > "ab", rope < "abc");
function count(text: string, word: string): number {
  let n = 0;
  let at = text.indexOf(word);
  while (at >= 0) {
    n++;
    at = text.indexOf(word, at + word.length);
  }
  return n;
}
console.log(count("the cat and the hat and the bat", "the"), count(rope, "abab"), count("", "a"));
