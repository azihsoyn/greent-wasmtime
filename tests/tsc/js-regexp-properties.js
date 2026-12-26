{ console.log(/\p{L}+/u.exec("12 été")[0], "naïve café 日本 x1".match(/[\p{L}\p{N}]+/gu), "a-b_c".split(/\P{Alphabetic}/u)); }
{ console.log("日本語テスト abc".match(/\p{Script=Han}+|\p{sc=Katakana}+/gu), "x😀y👍🏽".replace(/\p{Emoji_Presentation}/gu, "*"), /[^\p{L}]/u.exec("ab1c").index); }
{ console.log(/\p{Lu}/iu.test("a"), /\P{Lu}/iu.test("A"), /[\p{Ll}]/iu.test("É"), /^\p{Lu}/u.test("É"), /\p{L}/.test("p{L}"), /\P{Any}/u.test("a")); }
{ for (const p of ["\\p{Foo}", "\\p{L", "\\p", "[\\p{Nd}-z]", "\\p{gc=Han}", "\\p{}"]) try { console.log(new RegExp(p, "u").test("1")); } catch (e) { console.log(e.name, e.message); } }
{ const n = "Greek"; const re = new RegExp(`^\\p{L}+$`, "u"), r2 = new RegExp(String.raw`\p{Nd}`, "u"); console.log(re.test("abc"), r2.test("٣"), re.source); const slug = (s) => s.normalize("NFD").replace(/\p{M}/gu, ""); console.log(slug("Crème brûlée")); }
{ console.log("a1".replace(/(?<=\p{L})\p{N}/u, "!"), "x".match(/\p{Lu}/u)); }
for (const n of ["L", "Nd", "sc=Han", "scx=Grek", "Emoji", "ID_Start", "space", "P"]) { const re = { L: /\p{L}/u, Nd: /\p{Nd}/u, "sc=Han": /\p{sc=Han}/u, "scx=Grek": /\p{scx=Grek}/u, Emoji: /\p{Emoji}/u, ID_Start: /\p{ID_Start}/u, space: /\p{space}/u, P: /\p{P}/u }[n]; let c = 0; for (let i = 0; i < 0x500; i++) if (re.test(String.fromCharCode(i))) c += i; console.log(n, c); }
