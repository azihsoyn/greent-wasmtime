class P { static fn(f) { return (...a) => new P((res, rej, onC) => { a.push(onC); f(...a).then(res, rej); }); }
  #s = 1; #hs = []; #roc = true; #p; constructor(ex) { this.#p = new Promise((resolve) => { const onC = (h) => { this.#hs.push(h); }; Object.defineProperties(onC, { sr: { get: () => this.#roc, set: (b) => { this.#roc = b; } } }); ex(resolve, () => {}, onC); }); }
  then(a, b) { return this.#p.then(a, b); }
  cancel() { if (this.#s !== 1) return; this.#s = 2; for (const h of this.#hs) h(); console.log(this.#roc); } get isC() { return this.#s === 2; } }
Object.setPrototypeOf(P.prototype, Promise.prototype);
const f = P.fn((a, onC) => { onC.sr = false; onC(() => console.log("c2")); return new Promise((r) => setTimeout(r, 1, a)); }); (async () => { console.log(await f(3)); const h = f(4); h.cancel(); console.log(h.isC); })();
const q = new P((res) => res(5)); (async () => { console.log(await q, q.isC, q instanceof Promise); })();
