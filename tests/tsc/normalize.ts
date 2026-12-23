const words = ["e\u0301", "é", "abc", "ﬁ①Å", "が", "한글", "a\u0315\u0300\u05ae\u0062", "ｶﾞ", "\u1E9B\u0323", "\u{1D15F}", "\u2126"];
for (const w of words) console.log(["NFC", "NFD", "NFKC", "NFKD"].map((f) => [...w.normalize(f)].map((c) => c.codePointAt(0)!.toString(16)).join("_")).join(" "));
console.log("한글".normalize("NFD").normalize() === "한글", "café".normalize("NFD").replace(/[\u0300-\u036f]/g, ""));
try { "x".normalize("z"); } catch (e) { console.log((e as Error).name, (e as Error).message); }
let h = 0;
for (let c = 0x80; c < 0x500; c++) {
  const s = String.fromCodePoint(c);
  for (const f of ["NFC", "NFD", "NFKC", "NFKD"]) for (const x of ("a" + s + "\u0301\u0323" + s).normalize(f)) h = (h * 31 + x.codePointAt(0)!) % 1000000007;
}
console.log(h);
