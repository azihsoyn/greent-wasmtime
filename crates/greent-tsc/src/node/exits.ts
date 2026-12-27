// `process.on(...)` (`streams` in `modules.rs`). Only `exit` and `beforeExit`
// happen: WASI has no signals, and what is thrown and not caught ends the
// program at once.
import process from "process";
import { EventEmitter } from "node:events";

export const events = new EventEmitter();
__setAtExit((code: number): void => {
  if (code < 0) events.emit("beforeExit", process.exitCode ?? 0);
  events.emit("exit", code < 0 ? process.exitCode ?? 0 : code);
});
// The end of the program runs what is left, and then this.
__queueMicrotask(() => {});
