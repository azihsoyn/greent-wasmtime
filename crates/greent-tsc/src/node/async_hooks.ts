// `AsyncLocalStorage`. What runs later runs with the stores that were there
// when it was asked for: the lines of `library.ts` that start with `//%K `.

export class AsyncLocalStorage<T> {
  #off: boolean = false;
  run<R>(store: T, f: (...args: any[]) => R, ...args: any[]): R {
    const before = __context, now = new Map<unknown, unknown>(before);
    this.#off = false;
    now.set(this, store);
    __setContext(now);
    try { return f(...args); } finally { __setContext(before); }
  }
  exit<R>(f: (...args: any[]) => R, ...args: any[]): R {
    const before = __context, now = new Map<unknown, unknown>(before);
    now.delete(this);
    __setContext(now);
    try { return f(...args); } finally { __setContext(before); }
  }
  enterWith(store: T): void {
    const now = new Map<unknown, unknown>(__context);
    this.#off = false;
    now.set(this, store);
    __setContext(now);
  }
  getStore(): T | undefined {
    if (this.#off || !__context.has(this)) return undefined;
    return __context.get(this) as T;
  }
  disable(): void { this.#off = true; }
  static snapshot(): <R>(f: (...args: any[]) => R, ...args: any[]) => R {
    const own = __context;
    return <R>(f: (...args: any[]) => R, ...args: any[]): R => {
      const before = __context;
      __setContext(own);
      try { return f(...args); } finally { __setContext(before); }
    };
  }
  static bind(f: (...args: any[]) => any): (...args: any[]) => any {
    const own = __context;
    return (...args: any[]): any => {
      const before = __context;
      __setContext(own);
      try { return f(...args); } finally { __setContext(before); }
    };
  }
}
