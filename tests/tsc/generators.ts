function* count(n: number): Generator<number> {
  for (let i = 0; i < n; i++) yield i;
}
for (const x of count(3)) console.log(x);
function* two() { yield 1; yield 2; }
for (const x of two()) console.log(x);
console.log([...count(4)].length);
function* talk(): Generator<string, number, number> {
  let total = 0;
  const a = yield "first";
  total += a;
  const b = yield "second " + total;
  total += b * 2;
  return total;
}
const t = talk();
console.log(t.next(0).value);
console.log(t.next(5).value);
const r = t.next(7);
console.log(r.done, r.value);
console.log(t.next(1).done);
function* safe(): Generator<number, void, unknown> {
  try {
    yield 1;
    yield 2;
  } finally {
    console.log("closed");
  }
}
for (const x of safe()) { console.log(x); break; }
for (const x of safe()) console.log(x);
function* catches(): Generator<string, void, unknown> {
  while (true) {
    try {
      yield "ready";
      console.log("went on");
    } catch (e) {
      yield "caught " + (e as Error).message;
    }
  }
}
const c = catches();
console.log(c.next().value);
console.log(c.throw(new Error("x")).value);
console.log(c.next().value);
console.log(c.next().value);
console.log(c.return().done);
