import { Lines } from "node:readline";

type Output = { write(data: string): unknown };
// What lines are read from: `process.stdin` or a file.
interface Parts { part(): Buffer | null }
type Options = { input: Parts; output?: Output; prompt?: string; crlfDelay?: number; terminal?: boolean; historySize?: number };

export class Interface extends Lines {
  question(query: string): Promise<string> {
    return new Promise<string>((resolve) => { this.ask(query, resolve); });
  }
}
export function createInterface(options: Options): Interface { return new Interface(options); }
