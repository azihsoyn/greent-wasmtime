export namespace Geo {
  export interface P { x: number; y: number }
  export const zero: P = { x: 0, y: 0 };
  export function dist(a: P, b: P): number { return Math.hypot(a.x - b.x, a.y - b.y); }
  export namespace Deep { export const v = "deep"; }
  export enum Side { Left = 1, Right }
}
namespace Hidden { export const h = 5; }
export { Hidden as Shown };
