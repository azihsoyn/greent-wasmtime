// A text editor's model: a piece table, undo and redo, selections, commands with keys, and a tiny syntax highlighter.
type Source = "original" | "added";
interface Piece { readonly source: Source; readonly start: number; readonly length: number }
class PieceTable {
  #original: string; #added = ""; #pieces: Piece[];
  constructor(text = "") { this.#original = text; this.#pieces = text ? [{ source: "original", start: 0, length: text.length }] : []; }
  get length() { return this.#pieces.reduce((n, p) => n + p.length, 0); }
  #find(at: number): [index: number, offset: number] { let i = 0; for (; i < this.#pieces.length; i++) { const { length } = this.#pieces[i]!; if (at < length) return [i, at]; at -= length; } return [i, 0]; }
  insert(at: number, text: string) {
    const piece: Piece = { source: "added", start: this.#added.length, length: text.length }; this.#added += text;
    const [i, off] = this.#find(at); const p = this.#pieces[i];
    if (!p || off === 0) this.#pieces.splice(i, 0, piece);
    else this.#pieces.splice(i, 1, { ...p, length: off }, piece, { ...p, start: p.start + off, length: p.length - off });
  }
  delete(at: number, count: number): string {
    const gone = this.slice(at, at + count); const out: Piece[] = []; let pos = 0;
    for (const p of this.#pieces) { const from = Math.max(at - pos, 0), to = Math.min(at + count - pos, p.length); if (from >= to) out.push(p); else { if (from > 0) out.push({ ...p, length: from }); if (to < p.length) out.push({ ...p, start: p.start + to, length: p.length - to }); } pos += p.length; }
    this.#pieces = out; return gone;
  }
  slice(a = 0, b = this.length) { return this.toString().slice(a, b); }
  toString() { return this.#pieces.map(p => (p.source === "original" ? this.#original : this.#added).substr(p.start, p.length)).join(""); }
  *lines(): Generator<[number, string], void, undefined> { let n = 1; for (const l of this.toString().split("\n")) yield [n++, l]; }
}
type Edit = { kind: "insert"; at: number; text: string } | { kind: "delete"; at: number; count: number; gone?: string };
class Editor {
  private undoStack: Edit[][] = []; private redoStack: Edit[][] = []; cursor = 0;
  constructor(private_: PieceTable) { this.doc = private_; } readonly doc: PieceTable;
  private apply(e: Edit): Edit {
    switch (e.kind) {
      case "insert": this.doc.insert(e.at, e.text); this.cursor = e.at + e.text.length; return { kind: "delete", at: e.at, count: e.text.length };
      case "delete": { const text = this.doc.delete(e.at, e.count); this.cursor = e.at; return { kind: "insert", at: e.at, text }; }
      default: { const never: never = e; return never; }
    }
  }
  run(...edits: Edit[]) { this.undoStack.push(edits.map(e => this.apply(e)).reverse()); this.redoStack.length = 0; }
  private move(from: Edit[][], to: Edit[][]) { const edits = from.pop(); if (!edits) return false; to.push(edits.map(e => this.apply(e)).reverse()); return true; }
  undo = () => this.move(this.undoStack, this.redoStack);
  redo = () => this.move(this.redoStack, this.undoStack);
}
const commands = {
  type: (e: Editor, text: string) => e.run({ kind: "insert", at: e.cursor, text }),
  backspace: (e: Editor, n = 1) => { if (e.cursor >= n) e.run({ kind: "delete", at: e.cursor - n, count: n }); },
  replaceAll: (e: Editor, from: string | RegExp, to: string) => { const found = [...e.doc.toString().matchAll(new RegExp(from, "g"))].reverse(); e.run(...found.flatMap((m): Edit[] => [{ kind: "delete", at: m.index, count: m[0].length }, { kind: "insert", at: m.index, text: to }])); return found.length; },
} satisfies Record<string, (e: Editor, ...rest: never[]) => unknown>;
type Commands = typeof commands; type Rest<F> = F extends (e: Editor, ...rest: infer R) => unknown ? R : never;
const exec = <K extends keyof Commands>(e: Editor, k: K, ...rest: Rest<Commands[K]>) => (commands[k] as (e: Editor, ...r: unknown[]) => unknown)(e, ...rest);
const ed = new Editor(new PieceTable("let x = 1;\nlet y = x;"));
ed.cursor = 4; exec(ed, "type", "long"); console.log(String(ed.doc)); exec(ed, "backspace", 2); console.log(`${ed.doc}`, ed.cursor);
console.log(exec(ed, "replaceAll", /\blet\b/, "const"), ed.doc.toString()); console.log(ed.undo(), ed.undo(), ed.doc.slice(0, 14), ed.redo(), ed.redo(), ed.redo()); for (const [n, l] of ed.doc.lines()) console.log(String(n).padStart(3), l);
const rules: [name: string, re: RegExp][] = [["kw", /(?:let|const)\b/y], ["id", /[a-z]\w*/iy], ["num", /\d+/y], ["op", /[=;]/y], ["ws", /\s+/y]];
function* tokens(s: string) { let at = 0; next: while (at < s.length) { for (const [name, re] of rules) { re.lastIndex = at; const m = re.exec(s); if (m) { at = re.lastIndex; if (name !== "ws") yield { name, text: m[0], at: m.index }; continue next; } } throw new SyntaxError(`at ${at}`); } }
console.log([...tokens(ed.doc.toString())].map(t => `${t.name}:${t.text}@${t.at}`).join(" ")); console.log(Object.groupBy(tokens("let a = b;"), t => t.name).id?.length);
