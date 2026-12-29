// Forms of published TypeScript sources with threads: a list of words that is
// read once, decoders that take any `Iterable`, bound generators, and classes
// that extend `RegExp`.
import { go, Mutex } from "greent:threads";

type Ranks = readonly (string | readonly number[])[];

class Coder {
  private readonly ranks: Ranks;
  private readonly bytes = new Map<number, Uint8Array>();
  private readonly codes = new Map<string, number>();
  constructor(ranks: Ranks) {
    this.ranks = ranks;
    ranks.forEach((r, i) => {
      if (typeof r === "string") this.codes.set(r, i);
      else this.bytes.set(i, new Uint8Array(r));
    });
    this.encode = this.encode.bind(this);
    this.pieces = this.pieces.bind(this);
  }
  private piece(token: number): string | Uint8Array | undefined {
    const value = this.ranks[token];
    if (typeof value === "string") return value;
    if (typeof value === "object") {
      const bytes = this.bytes.get(token);
      if (bytes) return bytes;
    }
    return undefined;
  }
  *encode(text: string): Generator<number, void, undefined> {
    for (const word of text.split(" ")) {
      const code = this.codes.get(word);
      if (code !== undefined) yield code;
      else yield this.ranks.length - 1;
    }
  }
  *pieces(tokens: Iterable<number>): Generator<string, void, undefined> {
    for (const t of tokens) {
      const p = this.piece(t);
      if (p === undefined) throw new Error("no token " + t);
      yield typeof p === "string" ? p : "<" + p.join() + ">";
    }
  }
  size(tokens: Iterable<number>): string {
    if (Array.isArray(tokens)) return "list of " + tokens.length;
    let n = 0;
    for (const _ of tokens) n++;
    return "others " + n;
  }
}

const ranks: Ranks = [...Array.from({ length: 200 }, (_, i) => "word" + i), [7, 8]];
const coder = new Coder(ranks);
const { encode, pieces } = coder;
const lock = new Mutex();
const seen = new Map<string, number>();
const jobs: Promise<string>[] = [];
for (let j = 0; j < 12; j++) {
  jobs.push(go(async () => {
    const text = Array.from({ length: 50 }, (_, i) => "word" + ((i * 7 + j) % 210)).join(" ");
    const tokens = [...encode(text)];
    const back = [...pieces(tokens)];
    const known = back.filter((p) => !p.startsWith("<")).length;
    await lock.run(() => {
      for (const p of back) seen.set(p, (seen.get(p) ?? 0) + 1);
    });
    return `${j}: ${known} ${back.at(-1)} ${coder.size(tokens)} ${coder.size(new Set(tokens))}`;
  }));
}
for (const line of await Promise.all(jobs)) console.log(line);
let total = 0;
for (const n of seen.values()) total += n;
console.log(total, seen.size, seen.get("<7,8>"), [...seen.keys()].sort().slice(0, 4));
