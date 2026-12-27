import { go } from "greent:threads";
await go(async () => { await new Promise<void>(() => {}); });
