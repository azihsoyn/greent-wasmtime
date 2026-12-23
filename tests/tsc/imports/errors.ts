class Error {
  code: number;
  constructor(code: number) { this.code = code; }
}
export class Failure extends Error {}
export function attempt(n: number): string {
  try {
    if (n < 0) throw new Failure(n);
    return "fine";
  } catch (e) {
    if (e instanceof Error) return `failed ${e.code}`;
  }
  return "other";
}
