class P { constructor() { this.a = 1; } get g() { return 5; } } const p = new P(); console.log({ ...p }, Object.assign({}, p), Object.entries(p), JSON.stringify(p), structuredClone({ z: p }), p.g);
