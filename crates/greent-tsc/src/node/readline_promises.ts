import { Lines } from "node:readline";
import { ReadStream } from "greent:streams";

type Output = { write(data: string): unknown };
type Options = { input: ReadStream; output?: Output; prompt?: string; crlfDelay?: number; terminal?: boolean; historySize?: number };

export class Interface extends Lines {
  question(query: string): Promise<string> {
    return new Promise<string>((resolve) => { this.ask(query, resolve); });
  }
}
export function createInterface(options: Options): Interface { return new Interface(options); }
