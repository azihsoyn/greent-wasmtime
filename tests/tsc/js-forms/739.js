function p(b,n){b.l=n; b.rs=RS;} function RS(k){const v=this[this.l]; this.l+=k; return v;} function mk(n){return new Uint8Array(n)} const o=mk(4); p(o,2); o[2]=7; console.log(o.rs(1), o.l, o);
