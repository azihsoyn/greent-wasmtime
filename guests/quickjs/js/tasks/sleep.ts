// A task that waits, for measuring many waiting tasks.
import * as os from "qjs:os";

export async function nap(ms: number): Promise<number> {
    await os.sleepAsync(ms);
    return ms;
}
