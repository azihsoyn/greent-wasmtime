type Listener<T> = (v: T, old: T | undefined) => void;
function signal<T>(init: T) {
  let v = init;
  const ls: Listener<T>[] = [];
  const read = () => v;
  read.set = (n: T) => { const old = v; v = n; ls.forEach((l) => l(n, old)); };
  read.on = (l: Listener<T>) => { ls.push(l); return ls.length; };
  return read;
}
const c = signal(1);
console.log(c.on((v, o) => console.log(v, o)));
c.set(2);
c.set(c() + 5);
console.log(c());
const n = signal<string | null>(null);
n.on((v) => console.log(v?.length));
n.set("abc");
n.set(null);
