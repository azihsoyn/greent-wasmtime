// A method that reads what the same declaration makes later.
const env = { find() { return bag; } }, bag = {}; console.log(env.find() === bag);
(function () { const e2 = { find() { return b2; } }, b2 = {}; console.log(e2.find() === b2); })();
