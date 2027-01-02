import { strings, writeAll, writeText } from "greent:sys";

export class WriteStream {
  fd: number;
  isTTY: boolean = false;
  constructor(fd: number) { this.fd = fd; }
  write(data: string | Uint8Array): boolean {
    if (typeof data === "string") writeText(this.fd, data);
    else writeAll(this.fd, __raw(data), data.length, "");
    return true;
  }
}

function environ(): Record<string, string | undefined> {
  const out: Record<string, string | undefined> = {};
  for (const s of strings(true)) {
    const at = s.indexOf("=");
    if (at > 0) out[s.slice(0, at)] = s.slice(at + 1);
  }
  return out;
}

// For programs that compare it with their own path, which is the one that
// they had when they were compiled (`import_meta.rs`).
function ran(args: string[]): string[] {
  const main: string = "%main%";
  if (main !== "") args[0] = main;
  return args;
}

export class Process {
  get default(): any { return process; }
  // As in Node, the program that runs it comes first.
  argv: string[] = ["greent", ...ran(strings(false))];
  env: Record<string, string | undefined> = environ();
  platform: string = "wasi";
  arch: string = "wasm32";
  pid: number = 1;
  title: string = "greent";
  // The Node that the modules here follow.
  version: string = "v26.0.0";
  // Programs ask for the others to know where they run.
  versions: { node: string; unicode: string; bun?: string; deno?: string; electron?: string; nw?: string; webcontainer?: string } = { node: "26.0.0", unicode: "17.0" };
  execPath: string = "greent";
  stdout: WriteStream = new WriteStream(1);
  stderr: WriteStream = new WriteStream(2);
  private code: number | undefined = undefined;
  get exitCode(): number | undefined { return this.code; }
  set exitCode(code: number | undefined) {
    this.code = code;
    if (__self.id !== 0) __self.code = code ?? 0;
    else __exitCode(code ?? 0);
  }
  exit(code?: number): never {
    // Only the thread of a `Worker` ends.
    if (__self.id !== 0) throw new __ThreadExit(code ?? this.code ?? 0);
    __ending(code ?? this.code ?? 0);
    __flush();
    __wasi_proc_exit(code ?? this.code ?? 0);
    throw new Error("the program has ended");
  }
  nextTick(f: (...args: any[]) => any, ...args: any[]): void { __loop.tick(() => { f(...args); }); }
  emitWarning(what: unknown): void { console.error("(greent) Warning: " + (what instanceof Error ? what.message : what)); }
  cwd(): string { return this.env["PWD"] ?? "/"; }
  uptime(): number { return performance.now() / 1000; }
  hrtime(since?: [number, number]): [number, number] {
    const now = performance.now(), s = Math.floor(now / 1000), ns = Math.floor((now - s * 1000) * 1000000);
    if (since === undefined) return [s, ns];
    const [a, b] = since;
    return ns < b ? [s - a - 1, ns - b + 1000000000] : [s - a, ns - b];
  }
}

const process = new Process();
export default process;
