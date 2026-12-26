class P { x = 1; get y() { return this.x + 1; } m() { return this.x; } arrow = () => this.x; } const p = new P(); const q = { ...p, x: 9 }; console.log(q.x, q.arrow(), Object.keys(q).join());
