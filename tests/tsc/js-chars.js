const s = "héllo a"; const i = 1.5; let n = NaN;
console.log(s[0], s[1], s[-1], s[99], s[i], s[n], s["0"], s["length"], s[0] === "h", s[99] === "h", s[i] === "é", "a" === s[6], s[6] !== "a", s[2] == "l", s[0] === "he", s[0] === "");
function first(t) { const c = t[0]; if (c === undefined) return "none"; return c + c.toUpperCase(); } console.log(first(""), first("xy"));
function digits(t) { let out = 0; for (let i = 0; i < t.length; i++) { const c = t[i]; if (c >= "0" && c <= "9") out = out * 10 + (c.charCodeAt(0) - 48); else if (c === " ") out += 0; } return out; } console.log(digits("a1 2b3"));
let e = ""; for (let k = 0; k < 3; k++) e += "abc"[k] + "-"; console.log(e, "abc"[1], ("xyz"[5] || "?"), typeof "abc"[7], [..."ab"][0]);
{ const a = [1, "b", undefined, null]; const s = "ab1bnull"; console.log(s.indexOf(a[1]), s.includes(a[3]), s.slice(a[0]), s.slice(a[0], a[2]), s.startsWith(a[0]), s.split(a[1]), s.concat(a[0], a[2]), "x".repeat(a[0]), s.charAt(a[2]), String.fromCharCode(a[0] + 64), s.indexOf(a[1], a[2]), s.lastIndexOf(a[1], a[2])); }
