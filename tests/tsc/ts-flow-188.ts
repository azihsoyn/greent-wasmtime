// A text adventure: rooms, items, a parser for commands, and saved games.
const DIRECTIONS = ["north", "south", "east", "west"] as const;
type Direction = (typeof DIRECTIONS)[number];
const opposite = { north: "south", south: "north", east: "west", west: "east" } as const satisfies Record<Direction, Direction>;
interface Item { name: string; weight: number; use?(g: Game): string }
interface Room { title: string; items: Set<string>; exits: Partial<Record<Direction, { to: string; locked?: boolean }>> }
type Command = { verb: "go"; dir: Direction } | { verb: "take" | "drop" | "use"; item: string } | { verb: "look" | "inventory" } | { verb: "unknown"; text: string };
const isDirection = (s: string): s is Direction => (DIRECTIONS as readonly string[]).includes(s);
const aliases: { [k: string]: string } = { n: "north", s: "south", e: "east", w: "west", get: "take", i: "inventory", l: "look" };
function parse(text: string): Command {
  const [first = "", ...rest] = text.trim().toLowerCase().split(/\s+/).map((w) => aliases[w] ?? w).filter((w) => !["the", "a", "to"].includes(w));
  if (isDirection(first)) return { verb: "go", dir: first };
  switch (first) {
    case "go": { const [d] = rest; return d && isDirection(d) ? { verb: "go", dir: d } : { verb: "unknown", text }; }
    case "take": case "drop": case "use": return rest.length ? { verb: first, item: rest.join(" ") } : { verb: "unknown", text };
    case "look": case "inventory": return { verb: first };
    default: return { verb: "unknown", text };
  }
}
class Game {
  static readonly #items: ReadonlyMap<string, Item> = new Map(([
    { name: "lamp", weight: 2 }, { name: "gold", weight: 9 },
    { name: "rusty key", weight: 1, use: (g) => { const e = g.room.exits.east; if (!e?.locked) return "Nothing to unlock."; e.locked = false; return "Click!"; } },
  ] satisfies Item[]).map((i): [string, Item] => [i.name, i]));
  at = "hall"; bag: string[] = []; moves = 0;
  rooms: Record<string, Room> = {};
  link(a: string, dir: Direction, b: string, locked = false) { this.rooms[a]!.exits[dir] = { to: b, ...(locked && { locked }) }; this.rooms[b]!.exits[opposite[dir]] = { to: a }; return this; }
  add(id: string, title: string, ...items: string[]) { this.rooms[id] = { title, items: new Set(items), exits: {} }; return this; }
  get room() { return this.rooms[this.at]!; }
  get load() { return this.bag.reduce((n, i) => n + (Game.#items.get(i)?.weight ?? 0), 0); }
  run(text: string): string {
    const c = parse(text); this.moves++;
    switch (c.verb) {
      case "go": { const e = this.room.exits[c.dir]; if (!e) return `No way ${c.dir}.`; if (e.locked) return "It is locked."; this.at = e.to; return this.run("look"); }
      case "look": { this.moves--; const { title, items, exits } = this.room; return [title, items.size ? `Here: ${[...items].sort().join(", ")}.` : "", `Exits: ${Object.keys(exits).join(", ") || "none"}.`].filter(Boolean).join(" "); }
      case "take": if (!this.room.items.has(c.item)) return `There is no ${c.item}.`; if (this.load + Game.#items.get(c.item)!.weight > 10) return "Too heavy."; this.room.items.delete(c.item); this.bag.push(c.item); return `Taken: ${c.item}.`;
      case "drop": { const i = this.bag.indexOf(c.item); if (i < 0) return "You do not have it."; this.room.items.add(...(this.bag.splice(i, 1) as [string])); return "Dropped."; }
      case "use": return this.bag.includes(c.item) ? Game.#items.get(c.item)?.use?.(this) ?? "Nothing happens." : "You do not have it.";
      case "inventory": return this.bag.length ? this.bag.map((b, i) => `${i + 1}. ${b}`).join(" ") : "Empty.";
      case "unknown": return `I do not know "${c.text}".`;
    }
  }
  save() { return JSON.stringify(this, (_, v) => (v instanceof Set ? { set: [...v] } : v)); }
  static load(s: string) { return Object.assign(new Game(), JSON.parse(s, (_, v) => (v && typeof v === "object" && Array.isArray(v.set) ? new Set(v.set) : v))) as Game; }
}
const g = new Game().add("hall", "A hall.", "rusty key", "lamp").add("vault", "A vault.", "gold").add("yard", "A yard.").link("hall", "east", "vault", true).link("hall", "north", "yard");
for (const c of ["look", "e", "take the rusty key", "use rusty key", "take lamp", "go east", "get gold", "drop lamp", "take gold", "i", "west", "dance", "go up", "n", "use lamp"]) console.log(`> ${c}\n${g.run(c)}`);
const saved = g.save(); console.log(saved);
const h = Game.load(saved); console.log(h.at, h.moves, h.load, h.run("s"));
