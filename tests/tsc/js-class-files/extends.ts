export class A { q = 1; static R: any; }
interface O { k?: number; read?(this: B, n: number): void; }
export class B extends A { v: any; constructor(o?: O) { super(); if (o !== undefined) { const { k, read } = o; this.v = k; if (read !== undefined) read.call(this, 2); } } }
A.R = B;
