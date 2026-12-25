import { fileType } from "greent:sys";

// A terminal is a character device.
export function isatty(fd: number): boolean { return fd >= 0 && fd <= 2 && fileType(fd) === 2; }
