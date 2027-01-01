const o=new Uint8Array(3); o.l=2; o.name="q"; console.log(o, Object.keys(o), "l" in o, delete o.l, o.l); const b=Buffer.from("abc"); b.k={z:1}; console.log(b, b.k.z);
