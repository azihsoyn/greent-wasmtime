const s=require("stream"); const f=x=>x.Readable; const R=f(s); const o={highWaterMark:7}; const r=Reflect.construct(R,[o]); console.log(r.readableHighWaterMark);
