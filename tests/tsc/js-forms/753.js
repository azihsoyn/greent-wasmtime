const f=(d,k)=>d[k](); for (const k of ["toISOString","toUTCString","getTime","toDateString","toJSON"]) console.log(f(new Date(0),k));
