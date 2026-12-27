// Searches that look first for a character that every match has.
const texts = ["", "a", "_", "a_b_", "_x_ y", "say _this_ now", "**b** *i*", "x**y", "[a](b) ![c](d)", "\n_a_\n", "é_ü_ ", "aaa;bbb;c", "日本_語_", "\u{1f600}-\u{1f600}", "A-b_C", "(1)(2)"];
const patterns = [/(^|\W)_(.+?)_(?=\W|$)/g, /\*\*(.+?)\*\*/g, /\[([^\]]+)\]\(([^)\s]+)\)/g, /a|_/g, /(a)?_/g, /(?:x|y)*;/g, /_*b/g, /(_)+?b?/g, /(?=_)./g, /(?!a)\w_/g, /(?<=_)\w/g,
  /(?<!_)b/g, /\b_/g, /\B_/g, /$/g, /^/gm, /^_/gm, /;$/g, /-/gu, /.-./gu, /.-./g, /B/gi, /b_c/gi, /(?:)_?/g, /(a|b)+;/g, /(?:a*)*;/g, /(\()(\d)\)/g, /(.)\1;/g, /_{0}b/g, /a{2,};/g, /(?:_|)b/g, /()_/g, /[^_]_$/g, /(?:^|;)b/g, /語/g, /(?:a_){1}b/g];
for (const p of patterns) {
  const out = [];
  for (const t of texts) {
    const all = [...t.matchAll(p)].map((m) => m.index + ":" + JSON.stringify([...m]));
    out.push(all.join(" ") + "|" + t.search(p) + "|" + t.replace(p, "<$&>"));
  }
  console.log(String(p), out.join(" / "));
}
const y = /a_/y;
y.lastIndex = 2;
console.log(y.test("xxa_"), y.lastIndex, y.test("a_"), y.test("a_"), /b_/y.test("a b_"));
