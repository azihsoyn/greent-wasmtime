// `process.stdin` (`standard_input` in `modules.rs`).
import { ReadStream } from "greent:streams";
import { fileType } from "greent:sys";

export const stdin = new ReadStream(0, "", () => {});
stdin.isTTY = fileType(0) === 2;
