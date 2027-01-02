// A program with a function that greent-tsc cannot compile. It ends when it
// gets there, and nothing can catch that.
function load(name) {
  return new Intl.DurationFormat(name);
}
console.log("before");
try {
  if (process.argv.length > 2) load(process.argv[2]);
} catch (e) {
  console.log("caught");
} finally {
  console.log("finally");
}
console.log("after");
