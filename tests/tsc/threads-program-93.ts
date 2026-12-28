// Records of several shapes, made and summed by threads.
import { go, Mutex } from "greent:threads";

const read = (n: number) => {
  if (n % 3 === 0) return { cpu: n };
  if (n % 3 === 1) return { mem: n * 2 };
  return { cpu: n, mem: n * 2 };
};
const rows = [{ cpu: 1 }, { mem: 2 }, { cpu: 3, mem: 4 }, { disk: 5, mem: 6 }];
const total = { cpu: 0, mem: 0, disk: 0 };
const lock = new Mutex();

async function main() {
  await Promise.all(Array.from({ length: 6 }, (_, t) => go(async () => {
    const own = { cpu: 0, mem: 0, disk: 0 };
    for (let i = t; i < 60000; i += 6) {
      const r = read(i);
      own.cpu += r.cpu ?? 0;
      own.mem += r.mem ?? 0;
    }
    for (const r of rows) {
      own.cpu += r.cpu ?? 0;
      own.mem += r.mem ?? 0;
      own.disk += r.disk ?? 0;
    }
    await lock.run(() => {
      total.cpu += own.cpu;
      total.mem += own.mem;
      total.disk += own.disk;
    });
  })));
  console.log(total, rows, read(5));
}
await main();
