class V { constructor(n) { this.n = n; } valueOf() { return this.n; } } console.log([new V(3), new V(1)].sort((a, b) => a - b).map((v) => v.n), Math.max(new V(3), new V(8)), Number(new V(2)));
