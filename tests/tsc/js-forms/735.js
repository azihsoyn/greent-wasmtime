function p(b,n){b.l=n; b.rs=function(k){const v=this[this.l]; this.l+=k; return v;}} const o=Buffer.from([1,2,3]); p(o,1); console.log(o.rs(1), o.l);
