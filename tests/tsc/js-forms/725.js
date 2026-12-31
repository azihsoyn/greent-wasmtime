const s=require("stream"); const f=x=>x.Readable; const R=f(s); const r=new R({read(){console.log("in");r.push(null)},highWaterMark:7}); console.log(r.readableHighWaterMark); r.resume();
