console.log(new Set([3]).values().flatMap((x) => new Set([x, 1])).toArray());
