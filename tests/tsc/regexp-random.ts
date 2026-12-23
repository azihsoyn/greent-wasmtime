// Random patterns on random strings; prints hashes of all the matches.
let seed = 4242;
function rnd(n: number): number { seed = (Math.imul(seed, 1103515245) + 12345) & 0x7fffffff; return (seed >> 8) % n; }
const atoms = ["a", "b", "c", ".", "\\w", "\\d", "[ab]", "[^a]", "\\b", "^", "$", "1", "\\s", "[a-c1]", "\\B", "é", "\\W"];
const quants = ["", "", "", "", "*", "+", "?", "*?", "+?", "??", "{2}", "{1,2}", "{0,2}?", "{2,}"];
function pattern(depth: number): string {
  let out = "";
  const n = 1 + rnd(3);
  for (let i = 0; i < n; i++) {
    const k = rnd(12);
    let a = "";
    if (k < 7 || depth > 2) a = atoms[rnd(atoms.length)];
    else if (k === 7) a = "(" + pattern(depth + 1) + ")";
    else if (k === 8) a = "(?:" + pattern(depth + 1) + ")";
    else if (k === 9) a = "(" + pattern(depth + 1) + "|" + pattern(depth + 1) + ")";
    else if (k === 10) a = ["(?=", "(?!", "(?<=", "(?<!"][rnd(4)] + pattern(depth + 1) + ")";
    else a = "\\1";
    const q = quants[rnd(quants.length)];
    out += /^(\^|\$|\\b|\\B|\(\?<?[=!])/i.test(a) ? a : a + q;
  }
  return out;
}
function text(): string { let s = ""; const n = rnd(10); for (let i = 0; i < n; i++) s += "aabbc1 é\nA"[rnd(10)]; return s; }
let h = 0;
function mix(s: string): void { for (let i = 0; i < s.length; i++) h = (Math.imul(h, 31) + s.charCodeAt(i)) | 0; }
for (let round = 0; round < 2000; round++) {
  const p = pattern(0), flags = ["", "i", "m", "s", "u", "g", "gi", "y", "gu"][rnd(9)];
  let re: RegExp;
  let line = "/" + p + "/" + flags;
  try { re = new RegExp(p, flags); } catch (e) { line += " error"; mix(line); continue; }
  for (let k = 0; k < 4; k++) {
    const s = text();
    const m = re.exec(s);
    line += "|" + JSON.stringify(s) + ":";
    if (m) { line += m.index; for (let i = 0; i < m.length; i++) line += "," + (m[i] ?? "undefined"); }
    line += ";" + re.lastIndex + ";" + s.replace(re, "<$1$&>") + ";" + s.search(re) + ";" + s.split(re).join("_") ;
    re.lastIndex = 0;
  }
  mix(line);
  if (round % 200 === 0 || round === -1) console.log(round, h, round === -1 ? line : "");
}
