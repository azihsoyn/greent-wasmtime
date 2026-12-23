export function pick<T>(xs: T[], test: (x: T) => boolean): number {
  for (let i = 0; i < xs.length; i++) if (test(xs[i])) return i;
  return -1;
}
