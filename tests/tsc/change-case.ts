// `toUpperCase` and `toLowerCase`, also of characters that become several.
for (const s of ["", "abc", "ABC", "aBc1é", "ÀÉß straße ŉ ﬃ", "ΣΑΣ ΟΔΟΣ Σ", "Привет Мир", "𐐨𐐀x", "\ud800a", "a\udc00", "İI", "日本語abc", "x".repeat(40) + "É", "ΐ", "xAbC".slice(1), "@[`{"])
  console.log(JSON.stringify([s.toUpperCase(), s.toLowerCase(), s.toUpperCase().length, s.toLowerCase() === s]));
let h = 0;
for (let c = 0; c < 0x250; c++) {
  const s = "a" + String.fromCharCode(c) + "B", x = s.toUpperCase() + s.toLowerCase();
  for (let i = 0; i < x.length; i++) h = (h * 31 + x.charCodeAt(i)) | 0;
}
console.log(h);
