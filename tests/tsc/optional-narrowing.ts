type Node1 = { name?: string; next?: Node1; kind: "a" | "b"; v: string | number };
function f(n?: Node1): string {
  let out = "";
  if (n?.name) out += n.name.length;
  if (n?.next?.name !== undefined) out += "|" + n.next.name.toUpperCase();
  if (typeof n?.v === "string") out += "|" + n.v.charAt(0);
  if (n?.v === 3) out += "|" + (n.v + 1) + n.kind;
  if (!n?.next) return out + ".";
  return out + "/" + n.next.kind;
}
console.log(f(), f({ kind: "a", v: 3 }), f({ kind: "b", v: "xy", name: "abc", next: { kind: "a", v: 1, name: "in" } }), f({ kind: "a", v: 1, next: { kind: "b", v: "" } }));
// After `!== null`, an element is what its type says without null.
class Slot { n: number = 1; }
const slots: (Slot | null)[] = [null, null];
function slot(i: number): Slot { let s = slots[i]; if (s === null) { s = new Slot(); slots[i] = s; } s.n += 5; return s; }
console.log(slot(1).n, slot(1).n, slots);
