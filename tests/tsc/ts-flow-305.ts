// Names in quotes, tables made from a union of events, and lists without what is missing.
interface Headers2 {
  "content-type"?: string;
  "x-count": number;
  plain: string;
}
const h: Headers2 = { "x-count": 1, plain: "p" };
console.log("content-type" in h);
h["content-type"] = "text";
const { "content-type": type = "none", "x-count": count } = h;
console.log(type, count, h, JSON.stringify(h));
class Cache {
  "max-age" = 1;
  "is-old"(n: number) {
    return n > this["max-age"];
  }
}
const cache = new Cache();
cache["max-age"] += 2;
console.log(cache, cache["is-old"](3), cache["is-old"](4));
type Texts = { ok: string; 404: string; 200: string };
const texts: Texts = { ok: "o", 404: "none", 200: "yes" };
console.log(texts, texts[404], { ...texts, 100: "c" });
const seen: number[] = [];
const f = (n: number) => (seen.push(n), n);
console.log({ b: f(1), 5: f(2), 4: f(3) }, seen, JSON.stringify({ x: 1, 3: 2, 1: "a" }));

type Event2 = { type: "add"; id: number } | { type: "del"; id: number } | { type: "say"; text: string } | { type: "clear" };
type Handlers = { [E in Event2 as E["type"]]: (e: E) => void };
const ids = new Set<number>();
const handlers: Handlers = {
  add: (e) => ids.add(e.id),
  del: ({ id }) => {
    ids.delete(id);
  },
  say: (e) => console.log(e.text.toUpperCase()),
  clear: () => ids.clear(),
};
const send = (e: Event2) => (handlers[e.type] as (e: Event2) => void)(e);
send({ type: "add", id: 1 });
send({ type: "add", id: 2 });
send({ type: "del", id: 1 });
send({ type: "say", text: "hi" });
console.log(ids);
send({ type: "clear" });
console.log(ids.size);

interface Plugin {
  name: string;
}
const plugins = (all: (Plugin | false | null | undefined)[]) => (all.filter(Boolean) as Plugin[]).map((p) => p.name);
console.log(plugins([false, { name: "a" }, null, undefined, { name: "b" }]));
const classes = (...all: (string | false)[]) => (all.filter(Boolean) as string[]).join(" ");
console.log(classes("a", false, "b"));

type Deep<T> = { [K in keyof T]?: T[K] extends object ? Deep<T[K]> : T[K] };
type Conf = { port: number; db: { host: string; pool: { max: number } } };
const base: Conf = { port: 1, db: { host: "h", pool: { max: 5 } } };
const conf = (p: Deep<Conf> = {}): Conf => ({ ...base, ...p, db: { ...base.db, ...p.db, pool: { ...base.db.pool, ...p.db?.pool } } });
console.log(conf({ db: { pool: { max: 9 } } }), conf({ port: 2 }), conf().db.pool === base.db.pool);
