interface H { on?: (x: number) => number; off?(): string; n: number }
function f(h: H | undefined): void { console.log(h?.on?.(1), h?.off?.(), h?.n); }
f({ on: (x) => x + 1, n: 1 }); f({ off() { return "o"; }, n: 2 }); f(undefined);
class K { cb: (() => void) | null = null; m(): number { return 3; } }
const k = new K(); k.cb?.(); k.cb = () => console.log("cb"); k.cb?.(); console.log(k.m?.());
