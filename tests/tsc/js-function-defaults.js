// Defaults of functions that are called through a value.
{
  const f = (a, b = 5) => a + b;
  let g;
  g = f;
  console.log(g(1), g(1, 2));
}
{
  const f = (a, b = 5) => a + b;
  const g = f;
  console.log(g(1), g(1, 2));
}
{
  const f = (a, b = 5) => a + b;
  console.log(f(1), f(1, 2));
}
{
  const f = (a, b = "x") => a + b;
  const g = f;
  console.log(g(1), g(1, 2), g("a", "b"));
}
{
  const f = (a, b = 5) => a + b;
  const o = { f };
  console.log(o.f(1));
  console.log([1, 2].map((x) => f(x)));
}
{
  function f(a, b = 5) { return a + b; } const g = f;
  console.log(g(1), g(1, 2));
}
{
  function f(a, b = 5) { return a + b; } const run = (h) => h(1);
  console.log(run(f), run((a, b = 7) => a + b), run((a) => a));
}
{
  const h = ["a", "b", "c", "d"];
  function s(arr, o = 0) { return h[arr[o + 0]] + h[arr[o + 1]]; } var d = s;
  console.log(d([1, 2]));
}
{
  const h = ["a", "b", "c", "d"];
  function s(arr, o = 0) { return h[arr[o + 0]] + h[arr[o + 1]]; } let e = void 0;
  var d = s;
  e = d;
  console.log(e([1, 2]));
}
{
  const h = [];
  for (let i = 0; i < 4; i++) h.push((i + 10).toString(16));
  function s(arr, o = 0) { return h[arr[o + 0]] + h[arr[o + 1]]; } let e = void 0;
  var d = s;
  e = d;
  console.log(e([1, 2]), e(new Uint8Array([1, 2])));
}
{
  const h = [];
  for (let i = 0; i < 256; ++i) { h.push((i + 0x100).toString(16).substr(1)); } const f = (arr, o = 0) => (h[arr[o + 0]] + h[arr[o + 1]] + '-').toLowerCase();
  console.log(f([1, 255]), f(Buffer.from([1, 2])), f(new Uint8Array([7, 8])));
}
