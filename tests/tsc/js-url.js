const u = new URL("/a?b=1", "http://h.i");
console.log(u, Object.keys(u), u instanceof URL, String(u.searchParams), u.constructor.name);
try { new URL("nope"); } catch (e) { console.log(e.name, e.message, e.code, e.input); }
const { host, pathname, searchParams } = u;
console.log(host, pathname, Object.fromEntries(searchParams));
const build = (base, params) => { const url = new URL(base); for (const [k, v] of Object.entries(params)) url.searchParams.set(k, v); return url.toString(); };
console.log(build("http://a", { q: "x y", n: 3, t: true }));
const many = new URLSearchParams({ a: 1, b: [1, 2] });
console.log(many.toString(), [...many], many.get("a") === "1");
class Api { constructor(base) { this.base = new URL(base); } at(path) { return new URL(path, this.base).href; } }
console.log(new Api("http://a/v1/").at("users?id=1"));
