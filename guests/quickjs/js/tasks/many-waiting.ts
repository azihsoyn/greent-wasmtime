// M tasks that all wait at once for S ms; prints when they are all started
// (to measure memory from outside) and when they are done.
import { go } from "qjs:tasks";
import { nap } from "./sleep.ts";

const M = +scriptArgs[1], S = +scriptArgs[2];
const t = Date.now();
const all = Promise.all(Array.from({ length: M }, () => go(nap, S)));
print(`started ${M} in ${Date.now() - t} ms`);
const rs = await all;
print(`done ${rs.length} ${Date.now() - t} ms`);
