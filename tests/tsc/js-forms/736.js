function p(b,n){b.l=n; b.rs=function(k){const v=this[this.l]; this.l+=k; return v;}} const o=[1,2,3]; p(o,1); console.log(o.rs(1), o.l); const q=Buffer.from([4,5]); p(q,0); console.log(q.rs(1), q.l);
