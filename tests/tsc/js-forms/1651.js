const o = { bigint: BigInt, symbol: Symbol }; const k = "bigint"; console.log(o[k](4), (5n).constructor === o[k], o);
