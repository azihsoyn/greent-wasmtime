console.log((1n).constructor === BigInt, (1n).constructor.name, typeof (1n).constructor.prototype); const s = Symbol("q"); console.log(s.constructor === Symbol, s.constructor.name);
