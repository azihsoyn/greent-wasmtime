import { EventEmitter } from "node:events";

type Output = { write(data: string): unknown };
// What lines are read from: `process.stdin` or a file.
interface Parts { part(): Buffer | null }
type Options = { input: Parts; output?: Output; prompt?: string; crlfDelay?: number; terminal?: boolean; historySize?: number };

export class Lines extends EventEmitter {
  line: string = "";
  closed: boolean = false;
  #input: Parts;
  #output: Output | undefined;
  #prompt: string;
  // What was read and is not part of a line yet, from `#at` on.
  #rest: Buffer = Buffer.alloc(0);
  #at: number = 0;
  #runs: boolean = false;
  #paused: boolean = false;
  constructor(options: Options) {
    super();
    this.#input = options.input;
    this.#output = options.output;
    this.#prompt = options.prompt ?? "> ";
    this.#run();
  }
  #next(): string | null {
    let from = this.#at;
    while (true) {
      const end = this.#rest.indexOf(10, from);
      if (end >= 0) {
        const cut = end > this.#at && this.#rest[end - 1] === 13 ? end - 1 : end;
        const line = this.#rest.toString("utf8", this.#at, cut);
        this.#at = end + 1;
        return line;
      }
      const part = this.#input.part();
      if (part === null) {
        if (this.#at >= this.#rest.length) return null;
        const line = this.#rest.toString("utf8", this.#at);
        this.#at = this.#rest.length;
        return line;
      }
      const old = this.#rest.subarray(this.#at);
      from = old.length;
      this.#rest = from === 0 ? part : Buffer.concat([old, part]);
      this.#at = 0;
    }
  }
  on(name: string, f: (...args: any[]) => any): this {
    super.on(name, f);
    if (name === "line" || name === "close") this.#run();
    return this;
  }
  #run(): void {
    if (this.#runs) return;
    this.#runs = true;
    __setImmediate(() => {
      this.#runs = false;
      if (this.closed || this.#paused || this.listenerCount("line") + this.listenerCount("close") === 0) return;
      const line = this.#next();
      if (line === null) { this.close(); return; }
      this.line = line;
      this.emit("line", line);
      this.#run();
    });
  }
  // The answer to `query`; nothing comes after the end of the input.
  ask(query: string, done: (answer: string) => void): void {
    if (this.closed) throw new ClosedError();
    this.#output?.write(query);
    __setImmediate(() => {
      const line = this.#next();
      if (line === null) this.close();
      else done(line);
    });
  }
  setPrompt(prompt: string): void { this.#prompt = prompt; }
  getPrompt(): string { return this.#prompt; }
  prompt(): void { this.#output?.write(this.#prompt); }
  write(data: string): void { this.#output?.write(data); }
  pause(): this { this.#paused = true; return this; }
  resume(): this { this.#paused = false; this.#run(); return this; }
  close(): void {
    if (this.closed) return;
    this.closed = true;
    this.emit("close");
  }
  async *[Symbol.asyncIterator](): AsyncGenerator<string, void, unknown> {
    this.#paused = true;
    try {
      while (!this.closed) {
        const line = this.#next();
        if (line === null) return;
        yield line;
      }
    } finally {
      this.close();
    }
  }
}
class ClosedError extends Error {
  code: string = "ERR_USE_AFTER_CLOSE";
  constructor() { super("readline was closed"); }
}

export class Interface extends Lines {
  question(query: string, done: (answer: string) => void): void { this.ask(query, done); }
}
export function createInterface(options: Options): Interface { return new Interface(options); }
export function clearLine(to: Output, dir: number): boolean { to.write(dir < 0 ? "\x1b[1K" : dir > 0 ? "\x1b[0K" : "\x1b[2K"); return true; }
export function cursorTo(to: Output, x: number, y?: number): boolean {
  to.write(y === undefined ? "\x1b[" + (x + 1) + "G" : "\x1b[" + (y + 1) + ";" + (x + 1) + "H");
  return true;
}
