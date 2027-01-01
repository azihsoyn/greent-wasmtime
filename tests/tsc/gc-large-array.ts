// One array much larger than a card refers to new objects while it grows, so
// that many of its cards are marked in many collections of the young part.
import { go } from "greent:threads";

class Item {
  id: number;
  next: Item | null;
  constructor(id: number, next: Item | null) { this.id = id; this.next = next; }
}

function fill(n: number): Item[] {
  const all: Item[] = [];
  for (let i = 0; i < n; i++) all.push(new Item(i, i > 0 ? all[i - 1] : null));
  return all;
}

function check(all: Item[]): number {
  let wrong = 0;
  for (let i = 0; i < all.length; i++) {
    const next = all[i].next;
    if (all[i].id !== i || (i === 0 ? next !== null : next !== all[i - 1])) wrong++;
  }
  return wrong;
}

const all = fill(1000000);
const other = go(() => check(fill(200000)));
// Replace scattered elements, so that marked cards are far apart.
for (let round = 0; round < 20; round++) {
  for (let i = round; i < all.length; i += 997) all[i] = new Item(i, i > 0 ? all[i - 1] : null);
  for (let i = 0; i < 20000; i++) new Item(i, null);
}
let wrong = 0;
for (let i = 0; i < all.length; i++) if (all[i].id !== i) wrong++;
console.log(all.length, wrong, await other);
