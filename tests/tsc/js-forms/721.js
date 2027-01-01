const s=require("stream"); const f=x=>x.Readable; const R=f(s); const r=new R({read(){this.push("a");this.push(null)}}); r.on("data",d=>console.log(String(d))); console.log(r instanceof s.Readable);
