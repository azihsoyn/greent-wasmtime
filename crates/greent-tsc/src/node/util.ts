import { same } from "greent:same";

export function inspect(x: unknown): string { return __inspect(x); }
export function format(...args: unknown[]): string { return __format(...args); }
export function isDeepStrictEqual(a: unknown, b: unknown): boolean { return same(a, b, true); }

// A function whose last argument is called with an error or a value.
export function promisify(f: (...args: any[]) => any): (...args: any[]) => Promise<any> {
  return (...args: any[]): Promise<any> => new Promise<any>((resolve, reject) => {
    f(...args, (e: any, x: any): void => { if (e) reject(e); else resolve(x); });
  });
}
