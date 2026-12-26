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
  #values: T[] = [];
  #first: number = 0;
  // Those that wait for a value, and those that wait for room.
  #takers: ((r: IteratorResult<T, undefined>) => void)[] = [];
  #givers: (() => void)[] = [];

  // `capacity`: how many values wait before `send` does.
  constructor(capacity: number = 0) { this.#room = capacity; }

  // Resolves when there is room for `value`, or somebody took it.
  send(value: T): Promise<void> {
    this.#lock.lock();
    if (this.#closed) {
      this.#lock.unlock();
      return Promise.reject(new Error("send on a closed channel"));
    }
    const taker = this.#takers.shift();
    if (taker !== undefined) {
      this.#lock.unlock();
      taker({ value, done: false });
      return Promise.resolve();
    }
    const n = this.#values.push(value) - this.#first;
    if (n <= this.#room) {
      this.#lock.unlock();
      return Promise.resolve();
    }
    return new Promise<void>((resolve) => {
      this.#givers.push(__from_here(() => resolve()));
      this.#lock.unlock();
    });
  }

  // The next value, or `done` when the channel is closed and empty.
  recv(): Promise<IteratorResult<T, undefined>> {
    this.#lock.lock();
    if (this.#first < this.#values.length) {
      const value: T = this.#values[this.#first++];
      if (this.#first >= 32 && this.#first * 2 >= this.#values.length) {
        this.#values = this.#values.slice(this.#first);
        this.#first = 0;
      }
      const giver = this.#givers.shift();
      this.#lock.unlock();
      if (giver !== undefined) giver();
      const r: IteratorResult<T, undefined> = { value, done: false };
      return Promise.resolve(r);
    }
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
}

// `f` as a function that any thread can call, and that runs on this one,
// which waits for it.
function __from_here(f: () => void): () => void {
  const home = __here();
  __loop.waiting++;
  return () => home.post(() => { __loop.waiting--; f(); });
}
