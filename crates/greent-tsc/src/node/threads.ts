// `greent:threads`: functions that run on other cores.

// Runs `f` on a thread of its own, and gives what it returns. The objects
// that `f` uses are not copied: both threads see the same ones.
export function go<T>(f: () => T | Promise<T>): Promise<T> { return __go(f); }

let mutexes = 0;

// For objects that several threads change: one at a time between `lock()` and
// `unlock()`. The others wait, and their threads do nothing else meanwhile.
export class Mutex {
  #state: __I32 = __I32(1);
  // Mutexes that wait at the same place only wake each other for nothing.
  #at: number = 256 + 4 * (mutexes++ & 63);

  lock(): void {
    const state = this.#state, at = this.#at;
    if (__cas0(state) === 0) return;
    __here();
    while (true) {
      // Most holders are done in less time than it takes to sleep and to be
      // woken. Reads leave the word with the holder's core.
      for (let i = 0; i < 40; i = (i + 1) | 0) {
        if (__atomic("get", state, 0) === 0 && __cas0(state) === 0) return;
        for (let j = 0; j < 16; j = (j + 1) | 0) { }
      }
      const seen = __seen(at);
      if (__swap0(state, 2) === 0) return;
      __park(at, seen);
      if (__stuck()) __deadlocked();
    }
  }

  unlock(): void {
    if (__swap0(this.#state, 0) === 2) __unpark(this.#at);
  }

  // Runs `f` with the lock. `f` cannot wait: what it does after an `await`
  // is without the lock.
  run<T>(f: () => T): T {
    this.lock();
    try { return f(); } finally { this.unlock(); }
  }
}

// Values from any thread to any thread, in order.
export class Channel<T> {
  #lock: Mutex = new Mutex();
  #room: number;
  #closed: boolean = false;
  // A ring: `#count` values from `#first` on. Its length is a power of two.
  #values: (T | undefined)[] = [undefined, undefined, undefined, undefined];
  #first: number = 0;
  #count: number = 0;
  // Those that wait for a value, and those that wait for room.
  #takers: ((r: IteratorResult<T, undefined>) => void)[] = [];
  #givers: (() => void)[] = [];
  // What `send` gives when nobody has to wait.
  #sent: Promise<void> = Promise.resolve();

  // `capacity`: how many values wait before `send` does.
  constructor(capacity: number = 0) { this.#room = capacity; }

  // With the lock.
  #put(value: T): void {
    let all = this.#values;
    const n = this.#count, first = this.#first;
    if (n === all.length) {
      const more: (T | undefined)[] = [];
      for (let i = 0; i < n; i++) more.push(all[(first + i) & (n - 1)]);
      for (let i = 0; i < n; i++) more.push(undefined);
      this.#values = all = more;
      this.#first = 0;
      all[n] = value;
    } else {
      all[(first + n) & (all.length - 1)] = value;
    }
    this.#count = n + 1;
  }
  // With the lock, where there is a value. Gives up the lock.
  #take(): T {
    const all = this.#values, first = this.#first, value = all[first] as T;
    all[first] = undefined;
    this.#first = (first + 1) & (all.length - 1);
    this.#count--;
    const giver = this.#givers.length > 0 ? this.#givers.shift() : undefined;
    this.#lock.unlock();
    if (giver !== undefined) giver();
    return value;
  }

  // Resolves when there is room for `value`, or somebody took it.
  send(value: T): Promise<void> {
    this.#lock.lock();
    if (this.#closed) {
      this.#lock.unlock();
      return Promise.reject(new Error("send on a closed channel"));
    }
    const taker = this.#takers.length > 0 ? this.#takers.shift() : undefined;
    if (taker !== undefined) {
      this.#lock.unlock();
      taker({ value, done: false });
      return this.#sent;
    }
    this.#put(value);
    if (this.#count <= this.#room) {
      this.#lock.unlock();
      return this.#sent;
    }
    return new Promise<void>((resolve) => {
      this.#givers.push(__from_here(() => resolve()));
      this.#lock.unlock();
    });
  }

  // The next value, or `done` when the channel is closed and empty.
  recv(): Promise<IteratorResult<T, undefined>> {
    this.#lock.lock();
    if (this.#count > 0) {
      const r: IteratorResult<T, undefined> = { value: this.#take(), done: false };
      return Promise.resolve(r);
    }
    return this.#wait();
  }
  // With the lock, where there is no value. Gives up the lock.
  #wait(): Promise<IteratorResult<T, undefined>> {
    if (this.#closed) {
      this.#lock.unlock();
      const r: IteratorResult<T, undefined> = { value: undefined, done: true };
      return Promise.resolve(r);
    }
    return new Promise<IteratorResult<T, undefined>>((resolve) => {
      const home = __here();
      __loop.waiting++;
      this.#takers.push((r) => home.post(() => { __loop.waiting--; resolve(r); }));
      this.#lock.unlock();
    });
  }

  // Nothing more is sent; what is there can still be received.
  close(): void {
    this.#lock.lock();
    this.#closed = true;
    const takers = this.#takers;
    this.#takers = [];
    this.#lock.unlock();
    for (const t of takers) t({ value: undefined, done: true });
  }

  [Symbol.asyncIterator](): { next(): Promise<IteratorResult<T, undefined>> } {
    return { next: () => this.recv() };
  }
  // For `for await`, which is done with a result when it asks for the next:
  // all values that are there come in one.
  __each(): { next(): Promise<IteratorResult<T, undefined>> } {
    let one: { value: T; done: false } | undefined = undefined, all: Promise<IteratorResult<T, undefined>> | undefined = undefined;
    return {
      next: () => {
        this.#lock.lock();
        if (this.#count === 0) return this.#wait();
        const value = this.#take();
        if (one === undefined || all === undefined) {
          const r: { value: T; done: false } = { value, done: false };
          one = r;
          all = Promise.resolve<IteratorResult<T, undefined>>(r);
        } else {
          one.value = value;
        }
        return all;
      },
    };
  }
}

// `f` as a function that any thread can call, and that runs on this one,
// which waits for it.
function __from_here(f: () => void): () => void {
  const home = __here();
  __loop.waiting++;
  return () => home.post(() => { __loop.waiting--; f(); });
}
