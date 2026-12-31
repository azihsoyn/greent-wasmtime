function WS(k){for(var i=0;i<k;i++)this[this.l+i]=i; this.l+=k; return this;} function mk(b){b.l=0;b.ws=WS;return b} const K=mk; const X=globalThis.Foo||Map; new X(); console.log(mk([]).ws(2));
