const bc = new BroadcastChannel("news");
bc.onmessage = (e) => { if (e.data === "ping") bc.postMessage(`${self.name} saw ping`); };
postMessage("ready");
