import * as os from "qjs:os";
const parent = os.Worker.parent;
parent.onmessage = (e) => parent.postMessage(e.data);
parent.postMessage("ready");
