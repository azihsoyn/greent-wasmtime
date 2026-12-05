import * as os from "qjs:os";
function f(n) { return n === 0 ? 0 : 1 + f(n - 1); }
let msg;
try { f(1e7); msg = "no error"; } catch (e) { msg = `${e.name}: ${e.message}`; }
os.Worker.parent.postMessage(msg);
