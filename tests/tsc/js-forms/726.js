const s=require("stream"); const f=x=>x.Readable; const R=f(s); const r=new R({highWaterMark:7}); console.log(r.readableHighWaterMark, R===s.Readable);
