import { createHash, createHmac, randomBytes, randomUUID, randomInt, timingSafeEqual, randomFillSync } from "node:crypto";
import * as os from "node:os";
for (const k of ["md5", "sha1", "sha256"]) {
  for (const n of [0, 1, 55, 56, 63, 64, 65, 200]) console.log(k, n, createHash(k).update("é".repeat(n)).digest("hex"));
  console.log(createHmac(k, "key").update("a").update("b").digest("base64"), createHmac(k, "k".repeat(100)).update("x").digest("hex"));
}
console.log(createHash("sha256").update(Buffer.from([1, 2, 3])).digest());
console.log(randomBytes(8).length, /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(randomUUID()), randomUUID() !== randomUUID());
const seen = new Set<number>();
for (let i = 0; i < 200; i++) seen.add(randomInt(3, 6));
console.log([...seen].sort());
console.log(randomFillSync(new Uint8Array(70000)).some((x) => x > 0), timingSafeEqual(Buffer.from("ab"), Buffer.from("ab")));
try { createHash("nope"); } catch (e) { console.log((e as Error).message); }
console.log(os.EOL === "\n", os.endianness(), os.tmpdir().length > 0);
