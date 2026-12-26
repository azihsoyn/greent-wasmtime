const h = (v: string | string[]) => v.length + (v.includes("a") ? 1 : 0) + v.indexOf("b"); const k = (v: string | string[]) => v[0]; console.log(h("ab"), h(["b"]), k("xy"), k(["zz"])); 
