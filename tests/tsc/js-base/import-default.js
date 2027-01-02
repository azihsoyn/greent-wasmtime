import("events").then(async (m) => {
  console.log(typeof m.default, typeof m.EventEmitter, m.default === m.EventEmitter);
  const p = await import("path");
  console.log(typeof p.default, p.default.sep);
  const { default: fs } = await import("fs");
  console.log(typeof fs.readFileSync, typeof (await import("stream")).default.Readable);
});
