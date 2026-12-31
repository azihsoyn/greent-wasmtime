const s=require("stream"); const f=x=>x.Readable; const r=new s.Readable({read(){this.push("a");this.push(null)}}); r.on("data",d=>console.log(String(d))); console.log(typeof f(s));
