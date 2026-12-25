class Performance {
  now(): number { return performance.now(); }
}
const clock = new Performance();
export { clock as performance };
