import type { Channel } from "qjs:tasks";
export function noop(): number { return 0; }
export async function echo(ping: Channel<number>, pong: Channel<number>) {
    for (;;) {
        const { value } = await ping.recv();
        if (value < 0) return;
        await pong.send(value);
    }
}
export async function block(ch: Channel<number>) { await ch.recv(); }
export function fib(n: number): number { return n < 2 ? n : fib(n - 1) + fib(n - 2); }
export function fibs(n: number, times: number): number {
    let r = 0;
    for (let i = 0; i < times; i++) r += fib(n);
    return r;
}
