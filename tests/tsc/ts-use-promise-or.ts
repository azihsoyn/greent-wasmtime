async function use<T>(f: () => Promise<T> | T): Promise<T> { return await f(); }
async function use2<T>(f: () => T | Promise<T>): Promise<T> { return f(); }
(async () => { console.log(await use(async () => 1), await use(() => "s"), await use2(async () => [1]), await use2(() => 2)); })();
