// Classes of the library as values.
const AC = typeof AbortController === "function" ? AbortController : class AbortController { constructor() { this.signal = 1; } };
const c = new AC();
const seen = [];
c.signal.addEventListener("abort", (e) => seen.push(e.type));
console.log(c.signal.aborted, c instanceof AC, c instanceof AbortController, AC.name);
c.abort();
console.log(c.signal.aborted, c.signal.reason.name, seen);
const U = URL;
const u = new U("/b?x=1", "http://a/");
console.log(u.pathname, u instanceof URL, U.name, new U("http://c/").host);
const kinds = { params: URLSearchParams, encoder: TextEncoder, decoder: TextDecoder, target: EventTarget };
console.log(new kinds.params("a=1&b=2").get("b"), new kinds.decoder().decode(new kinds.encoder().encode("hé")));
const t = new kinds.target();
t.addEventListener("x", () => console.log("x"), { once: true });
t.dispatchEvent(new Event("x"));
t.dispatchEvent(new Event("x"));
class Bus extends EventTarget {
  send(type) { return this.dispatchEvent(new Event(type)); }
}
const bus = new Bus();
bus.addEventListener("go", () => console.log("go"));
console.log(bus.send("go"), typeof AbortSignal, typeof Event);
