const a = process.hrtime.bigint(); const b = process.hrtime.bigint(); console.log(typeof a, b >= a, b - a < 1000000000n);
