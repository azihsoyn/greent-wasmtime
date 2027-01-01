const s=require("stream"); const f=x=>x.Writable; const R=f(s); const r=new R({highWaterMark:7}); console.log(r.writableHighWaterMark);
