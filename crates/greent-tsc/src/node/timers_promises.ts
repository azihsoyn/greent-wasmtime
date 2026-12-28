type Options = { signal?: AbortSignal; ref?: boolean };

class AbortError extends Error {
  code: string = "ABORT_ERR";
  constructor(reason: unknown) { super("The operation was aborted", { cause: reason }); this.name = "AbortError"; }
}

function later<T>(value: T, signal: AbortSignal | undefined, start: (job: () => void) => () => void): Promise<T> {
  if (signal === undefined) return new Promise<T>((resolve) => { start(() => resolve(value)); });
  if (signal.aborted) return Promise.reject(new AbortError(signal.reason));
  return new Promise<T>((resolve, reject) => {
    let cancel: () => void = () => {};
    const stop = (): void => { cancel(); reject(new AbortError(signal.reason)); };
    cancel = start(() => { signal.removeEventListener("abort", stop); resolve(value); });
    signal.addEventListener("abort", stop, { once: true });
  });
}

function setTimeoutLater<T = void>(ms?: number, value?: T, options?: Options): Promise<T> {
  return later<T>(value as T, options?.signal, (job) => { const t = __setTimeout(job, ms ?? 1); return () => __clearTimeout(t); });
}
function setImmediateLater<T = void>(value?: T, options?: Options): Promise<T> {
  return later<T>(value as T, options?.signal, (job) => { const t = __setImmediate(job); return () => __clearImmediate(t); });
}
async function* setIntervalLater<T = void>(ms?: number, value?: T, options?: Options): AsyncGenerator<T, void, unknown> {
  const every = Math.max(1, ms ?? 1);
  let next = performance.now();
  while (true) {
    next += every;
    await setTimeoutLater(Math.max(0, next - performance.now()), undefined, options);
    yield value as T;
  }
}
class Scheduler {
  wait(ms: number, options?: Options): Promise<void> { return setTimeoutLater<void>(ms, undefined, options); }
  yield(): Promise<void> { return setImmediateLater<void>(); }
}
export const scheduler = new Scheduler();
// Under other names here, as those are functions of the language too.
export { setTimeoutLater as setTimeout, setImmediateLater as setImmediate, setIntervalLater as setInterval };
