function p(b,n){b.l=n;} function mk(n){return typeof Buffer!=="undefined"?Buffer.alloc(n):new Uint8Array(n)} function g(){const q=mk(3); p(q,1); return q} console.log(g().l, g().length);
