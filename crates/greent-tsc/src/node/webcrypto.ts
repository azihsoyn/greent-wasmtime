// The global `crypto` as a value: what `node:crypto` has of it.
import { getRandomValues, randomUUID } from "node:crypto";

export const webcrypto: any = { getRandomValues, randomUUID };
