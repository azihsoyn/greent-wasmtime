class L { #q = []; enqueue(r) { this.#q.push(r); } dequeue() { return this.#q.shift(); } get size() { return this.#q.length; } }
class Q extends EventTarget { #p = 0; #c; #paused; #k; #q; #ig; constructor(o) { super(); const { concurrency = Infinity, autoStart = true, k = L } = o ?? {}; this.#ig = true; this.#k = k; this.#q = new this.#k(); this.concurrency = concurrency; this.#paused = !autoStart; }
  get #ia() { if (this.#ig) { return true; } return false; } get #ca() { return this.#p < this.#c; }
  get concurrency() { return this.#c; } set concurrency(n) { if (!(typeof n === "number" && n >= 1)) throw new TypeError("no"); this.#c = n; this.#all(); }
  #try() { if (this.#q.size === 0) return false; if (!this.#paused) { if (this.#ia && this.#ca) { const j = this.#q.dequeue(); j(); return true; } } return false; }
  #all() { while (this.#try()) { } }
  get size() { return this.#q.size; } get pending() { return this.#p; } get isPaused() { return this.#paused; }
  add(f) { return new Promise((res) => { const run = async () => { this.#p++; const r = await f(); this.#p--; this.#all(); res(r); }; this.#q.enqueue(run); this.dispatchEvent(new CustomEvent("add")); this.#try(); }); } }
const q = new Q({ concurrency: 2 }); const all = [1, 2, 3].map((i) => q.add(async () => i)); console.log(q.size, q.pending, q.isPaused); Promise.all(all).then((a) => console.log(a));
