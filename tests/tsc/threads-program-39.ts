// Lexers on threads whose peek gives undefined at the end.
import { go } from "greent:threads";
class L { #i = 0; readonly #s: string; constructor(s: string) { this.#s = s; } peek() { return this.#s[this.#i]; } next() { return this.#s[this.#i++]; } words() { const out: string[] = []; let w = ""; while (this.peek() !== undefined) { const c = this.next(); if (c === " ") { if (w) out.push(w); w = ""; } else w += c; } if (w) out.push(w); return out; } }
const texts = Array.from({ length: 24 }, (_, i) => "ab cde f ".repeat(i + 1) + "x".repeat(i)); const all = await Promise.all(texts.map((t) => go(() => new L(t).words()))); console.log(all.map((w) => w.length).join(), all[3], all.flat().length); const l = new L(""); console.log(await go(() => l.peek() === undefined), l.next() ?? "end");
