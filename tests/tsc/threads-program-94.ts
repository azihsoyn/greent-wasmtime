// A tokenizer and a checker of brackets that threads run over parts of a text.
import { go } from "greent:threads";

type Count = { names: number; numbers: number; marks: number; strings: number; depth: number; hash: number };

function scan(s: string): Count {
  const n: Count = { names: 0, numbers: 0, marks: 0, strings: 0, depth: 0, hash: 7 };
  let i = 0, depth = 0;
  while (i < s.length) {
    const c = s[i];
    if (c === " " || c === "\n") { i++; continue; }
    if (c >= "a" && c <= "z" || c === "_") {
      while (i < s.length && (s[i] >= "a" && s[i] <= "z" || s[i] === "_")) { n.hash = (n.hash * 31 + s.codePointAt(i)!) | 0; i++; }
      n.names++;
      continue;
    }
    if ("0" <= c && "9" >= c) {
      while (s.charAt(i) >= "0" && s.charAt(i) <= "9") i++;
      n.numbers++;
      continue;
    }
    switch (c) {
      case "\"":
        i++;
        while (i < s.length && s.charAt(i) !== "\"") i += s[i] === "\\" ? 2 : 1;
        n.strings++;
        break;
      case "(": case "[": case "{":
        depth++;
        n.depth = Math.max(n.depth, depth);
        break;
      case ")": case "]": case "}":
        depth--;
        break;
      default:
        n.marks++;
    }
    i++;
  }
  return n;
}

async function main() {
  const line = "let total_x = call(12, [3, {a: \"q\\\"r\"}]) + 45;\n";
  const parts = Array.from({ length: 6 }, (_, i) => line.repeat(400 + i * 10));
  const got = await Promise.all(parts.map((p) => go(() => scan(p))));
  console.log(got);
  console.log(got.reduce((a, c) => a + c.names + c.numbers + c.strings + c.marks, 0), scan(""), scan("\""));
}
await main();
