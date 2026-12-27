// A layout engine: a tree of boxes with flex rules, visitors and text output.
interface Size { readonly w: number; readonly h: number }
interface Rect extends Size { readonly x: number; readonly y: number }
interface Constraints { max: Size; min?: Partial<Size> }
abstract class Box {
  protected rect: Rect = { x: 0, y: 0, w: 0, h: 0 };
  abstract measure(c: Constraints): Size;
  abstract get children(): readonly Box[];
  layout(at: { x: number; y: number }, size: Size): void { this.rect = { ...at, ...size }; }
  *walk(depth = 0): Generator<[Box, number], void, undefined> { yield [this, depth]; for (const c of this.children) yield* c.walk(depth + 1); }
  get frame(): Rect { return this.rect; }
  draw(g: Grid) { for (const c of this.children) c.draw(g); }
}
class Grid {
  private cells: string[][];
  constructor(w: number, h: number) { this.cells = Array.from({ length: h }, () => Array<string>(w).fill(" ")); }
  put(x: number, y: number, s: string) { [...s].forEach((c, i) => { const row = this.cells[y]; if (row && x + i < row.length && x + i >= 0) row[x + i] = c; }); }
  toString() { return this.cells.map((r) => r.join("").trimEnd()).join("\n"); }
}
class Text extends Box {
  private lines: string[] = [];
  readonly text: string;
  constructor(text: string) { super(); this.text = text; }
  get children() { return []; }
  measure({ max }: Constraints): Size {
    this.lines = this.text.split(/\s+/).reduce<string[]>((ls, w) => { const last = ls.at(-1); if (last !== undefined && last.length + w.length + 1 <= max.w) ls[ls.length - 1] = `${last} ${w}`; else ls.push(w); return ls; }, []);
    return { w: Math.max(...this.lines.map((l) => l.length)), h: this.lines.length };
  }
  override draw(g: Grid) { this.lines.forEach((l, i) => g.put(this.rect.x, this.rect.y + i, l)); }
}
class Border extends Box {
  child: Box; title?: string;
  constructor(child: Box, title?: string) { super(); this.child = child; this.title = title; }
  get children() { return [this.child]; }
  measure({ max }: Constraints): Size { const s = this.child.measure({ max: { w: max.w - 2, h: max.h - 2 } }); return { w: s.w + 2, h: s.h + 2 }; }
  override layout(at: { x: number; y: number }, size: Size) { super.layout(at, size); this.child.layout({ x: at.x + 1, y: at.y + 1 }, { w: size.w - 2, h: size.h - 2 }); }
  override draw(g: Grid) {
    const { x, y, w, h } = this.rect, bar = "-".repeat(w - 2);
    g.put(x, y, `+${this.title ? this.title.slice(0, w - 2).padEnd(w - 2, "-") : bar}+`);
    for (let i = 1; i < h - 1; i++) { g.put(x, y + i, "|"); g.put(x + w - 1, y + i, "|"); }
    g.put(x, y + h - 1, `+${bar}+`); super.draw(g);
  }
}
type Axis = "row" | "column";
class Flex extends Box {
  readonly axis: Axis; readonly items: { box: Box; grow?: number }[]; private sizes: Size[] = [];
  constructor(axis: Axis, ...items: ({ box: Box; grow?: number } | Box)[]) { super(); this.axis = axis; this.items = items.map((i) => (i instanceof Box ? { box: i } : i)); }
  get children() { return this.items.map((i) => i.box); }
  measure({ max }: Constraints): Size {
    const main = this.axis === "row" ? "w" : "h", cross = main === "w" ? "h" : "w";
    let left = max[main];
    this.sizes = this.items.map(({ box }) => { const s = box.measure({ max: { ...max, [main]: left } as Size }); left -= s[main]; return s; });
    const grow = this.items.reduce((n, i) => n + (i.grow ?? 0), 0);
    if (grow > 0 && left > 0) this.sizes = this.sizes.map((s, i) => ({ ...s, [main]: s[main] + Math.floor((left * (this.items[i].grow ?? 0)) / grow) }));
    const total = this.sizes.reduce((n, s) => n + s[main], 0), across = Math.max(0, ...this.sizes.map((s) => s[cross]));
    return main === "w" ? { w: total, h: across } : { w: across, h: total };
  }
  override layout(at: { x: number; y: number }, size: Size) {
    super.layout(at, size); let { x, y } = at;
    this.items.forEach(({ box }, i) => { const s = this.sizes[i]; if (this.axis === "row") { box.layout({ x, y }, { w: s.w, h: size.h }); x += s.w; } else { box.layout({ x, y }, { w: size.w, h: s.h }); y += s.h; } });
  }
}
const ui = new Border(new Flex("column", new Text("Hello layout"), new Flex("row", { box: new Border(new Text("left side"), "L"), grow: 1 }, { box: new Border(new Text("the right side wraps here")), grow: 2 })), "main");
const max = { w: 34, h: 12 };
ui.layout({ x: 0, y: 0 }, ui.measure({ max }));
const g = new Grid(max.w, max.h); ui.draw(g);
console.log(String(g).trimEnd());
for (const [b, d] of ui.walk()) console.log("  ".repeat(d) + b.constructor.name, Object.values(b.frame).join(","));
