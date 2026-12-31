const a = []; a[1] = "x"; const b = [...a]; console.log(b, a.slice(), a.concat([1]), JSON.stringify(a), a.join("-"));
