function p(b,n){b.l=n;} const o=new Uint8Array(4); p(o,1); const s=o.slice(1); console.log(s.l, o.l); const u=new Uint16Array(2); p(u,5); console.log(u.l);
