// The parts of `node:os` that WASI can answer.
import process from "process";

export const EOL = "\n";
export const devNull = "/dev/null";
export function platform(): string { return process.platform; }
export function arch(): string { return process.arch; }
export function type(): string { return "WASI"; }
export function release(): string { return "1.0.0"; }
export function endianness(): string { return "LE"; }
export function hostname(): string { return process.env["HOSTNAME"] ?? "localhost"; }
export function homedir(): string { return process.env["HOME"] ?? "/"; }
export function tmpdir(): string {
  const dir = process.env["TMPDIR"] ?? process.env["TMP"] ?? process.env["TEMP"] ?? "/tmp";
  return dir.length > 1 && dir.endsWith("/") ? dir.slice(0, -1) : dir;
}
// How many threads greent runs at once, and as many CPUs, of which nothing
// else is known.
export function availableParallelism(): number { return __parallel(); }
export interface CpuInfo { model: string; speed: number; times: { user: number; nice: number; sys: number; idle: number; irq: number } }
export function cpus(): CpuInfo[] {
  return Array.from({ length: __parallel() }, (): CpuInfo => ({ model: "unknown", speed: 0, times: { user: 0, nice: 0, sys: 0, idle: 0, irq: 0 } }));
}
