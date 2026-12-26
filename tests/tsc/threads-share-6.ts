import { go } from "greent:threads";
const { promise, resolve } = Promise.withResolvers<string>();
const got = Promise.all(Array.from({ length: 4 }, (_, i) => go(async () => { if (i === 0) { await new Promise((r) => setTimeout(r, 5)); resolve("x"); } return (await promise) + i; }))); console.log(await got);
