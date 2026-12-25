export function total(xs: number[]): number { let t = 0; const seen = [0]; for (const x of xs) { t += x; seen.push(x); } return t + seen.length; }
export class Box { v: number; constructor(v: number) { this.v = v; } put(v: number): void { this.v = v; } get(): number { return this.v; } }
