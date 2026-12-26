type R = { id: number; tag?: string }; const a: R[] = Array.from({ length: 3 }, (_, id) => ({ id, ...(id % 2 ? {} : { tag: `t${id}` }) })); console.log(a);
