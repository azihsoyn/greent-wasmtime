const s=require("stream"); let k; function set_readable(R){k=R} if(typeof s!=="undefined"&&(s||{}).Readable)set_readable(s.Readable); console.log(typeof k);
