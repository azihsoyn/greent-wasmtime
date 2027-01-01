class Item { id: number; next: Item | null; constructor(id: number, next: Item | null) { this.id = id; this.next = next; } }
const keep: Item[] = [];
for (let i = 0; i < 6000000; i++) keep.push(new Item(i, i > 0 ? keep[i - 1] : null));
console.log(keep.length, keep[5999999].next!.id);
