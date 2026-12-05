import * as os from "qjs:os";
const w = new os.Worker("./deep-worker.js");
w.onmessage = (e) => { print(e.data); w.onmessage = null; };
